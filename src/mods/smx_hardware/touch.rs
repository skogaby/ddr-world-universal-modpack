//! The SMX overlay as a `touch_input` consumer (priority 0).
//!
//! Capture, coordinate mapping and the IR lift grace live in
//! `services::touch_input`; this file only hit-tests and presses. A Down on
//! an overlay button presses it and claims the contact, so nothing else
//! (touch-controls) ever sees that finger; the contact's closing event
//! (Tap / DragEnd / Swipe / Cancel, delivered once its lift grace expired)
//! releases the button it pressed — release by contact, never by position
//! (fixes SpiceManiaX's stuck-press on drag-off). A Down that misses every
//! button passes.
//!
//! The SMX cabinet's touchscreen is an IR frame, not a glass digitizer:
//! the beam plane sits above the glass, so one physical press arrives as a
//! down/up/down flutter as the finger crosses the plane (cabinet deploy #1:
//! the visibility toggle double-fired, edge buttons multi-pressed). The
//! shared lift grace absorbs it — a re-press inside the grace re-attaches
//! to the same contact, so the button's HELD bit never clears across the
//! flutter and edge-driven actions fire once. The "Touch Debounce" row
//! sets that grace (`touch_input::set_lift_grace_ms`); the overlay also
//! marks the mouse as a touchscreen so the grace applies to touch frames
//! Windows reports as a mouse (the usual case under Wine). While
//! `touch-controls` is enabled its config owns the recognizer parameters
//! (`touch_controls::owns_gesture_params`): the overlay then leaves them
//! alone, the debounce row still sets the shared grace and mirrors it into
//! that section, and [`reapply_params`] hands them back when it is
//! disabled. A button two contacts hold is released only when the last of
//! them ends.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::sync::Mutex;

use crate::log_info;
use crate::services::touch_input::{self, Claim, TouchEvent};

use super::{input_inject, overlay, overlay_model};

/// The overlay sees every contact first (design R36).
const PRIORITY: i32 = 0;
/// Contacts tracked at once (touch_input tracks 16).
const MAX_CONTACTS: usize = 16;

/// The registered consumer id (usize::MAX = none).
static CONSUMER_ID: AtomicUsize = AtomicUsize::new(usize::MAX);

/// contact id → pressed button index.
static CONTACTS: Mutex<Vec<(u32, usize)>> = Mutex::new(Vec::new());

static FIRST_HIT_LOGGED: AtomicBool = AtomicBool::new(false);

/// The debounce window (the overlay's own grace when it owns the params).
static DEBOUNCE_MS: AtomicU32 = AtomicU32::new(150);

/// The overlay's recognizer parameters: its debounce as the touch grace,
/// the mouse treated as a touchscreen.
fn apply_own_params() {
    let mut params = touch_input::params();
    params.grace_touch_ms = DEBOUNCE_MS.load(Ordering::Acquire);
    params.mouse_is_touchscreen = true;
    touch_input::set_params(params);
}

/// Arm the overlay's touch handling (mod enable): register the consumer and
/// set the shared lift grace to the debounce window (unless touch-controls
/// owns the parameters).
pub fn activate(debounce_ms: u32) {
    DEBOUNCE_MS.store(debounce_ms, Ordering::Release);
    if !crate::mods::touch_controls::owns_gesture_params() {
        apply_own_params();
    }
    if CONSUMER_ID.load(Ordering::Acquire) == usize::MAX {
        let id = touch_input::register_consumer(PRIORITY, on_event);
        CONSUMER_ID.store(id, Ordering::Release);
    }
}

/// touch-controls released the parameters: restore the overlay's while it
/// is active.
pub fn reapply_params() {
    if CONSUMER_ID.load(Ordering::Acquire) != usize::MAX {
        apply_own_params();
    }
}

/// Live debounce-window update (the mod menu's "Touch Debounce" row).
pub fn set_debounce_ms(ms: u32) {
    DEBOUNCE_MS.store(ms, Ordering::Release);
    touch_input::set_lift_grace_ms(ms);
    crate::mods::touch_controls::on_shared_grace_changed(ms);
}

/// Remove the consumer and release every held button (mod disable).
pub fn deactivate() {
    let id = CONSUMER_ID.swap(usize::MAX, Ordering::AcqRel);
    if id != usize::MAX {
        touch_input::remove_consumer(id);
    }
    let held = CONTACTS
        .lock()
        .map(|mut c| std::mem::take(&mut *c))
        .unwrap_or_default();
    for (_, index) in held {
        overlay::set_button_state(index, false);
    }
}

/// The consumer (game thread, from the touch_input drain).
fn on_event(ev: &TouchEvent) -> Claim {
    match *ev {
        TouchEvent::Down { contact, at, .. } => handle_down(contact, at.x, at.y),
        TouchEvent::Tap { contact, .. }
        | TouchEvent::DragEnd { contact, .. }
        | TouchEvent::Swipe { contact, .. }
        | TouchEvent::Cancel { contact } => {
            handle_end(contact);
            Claim::Pass
        }
        _ => Claim::Pass,
    }
}

/// A contact went down at canvas (x, y): press the button under it.
fn handle_down(contact: u32, x: f32, y: f32) -> Claim {
    let visible = [overlay::is_visible(0), overlay::is_visible(1)];
    let Some(index) = overlay_model::hit_test(overlay::buttons(), visible, overlay::scale(), x, y)
    else {
        return Claim::Pass;
    };
    if let Ok(mut c) = CONTACTS.lock() {
        if c.iter().any(|(id, _)| *id == contact) {
            return Claim::Claimed; // duplicate down for a tracked contact
        }
        if c.len() >= MAX_CONTACTS {
            return Claim::Pass;
        }
        c.push((contact, index));
    }
    if let Some((button, edge)) = overlay::set_button_state(index, true) {
        if !FIRST_HIT_LOGGED.swap(true, Ordering::Relaxed) {
            // Never log WHICH pinpad key (or where): the first press of a
            // boot can be a PIN digit.
            let kind = match button.kind {
                overlay_model::ButtonKind::Pinpad(_) => "Pinpad".to_string(),
                other => format!("{:?}", other),
            };
            log_info!(
                "SmxTouch: first button hit (P{} {})",
                button.player + 1,
                kind
            );
        }
        if edge && button.kind == overlay_model::ButtonKind::CardIn {
            input_inject::on_card_button(button.player);
        }
    }
    Claim::Claimed
}

/// A contact ended: release its button unless another contact holds it.
fn handle_end(contact: u32) {
    let release = CONTACTS.lock().ok().and_then(|mut c| {
        let i = c.iter().position(|(id, _)| *id == contact)?;
        let (_, index) = c.swap_remove(i);
        (!c.iter().any(|&(_, other)| other == index)).then_some(index)
    });
    if let Some(index) = release {
        overlay::set_button_state(index, false);
    }
}
