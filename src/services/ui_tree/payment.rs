//! Mode select's payment windows for touch controls (design R67 / R74,
//! §4.8 `payment.rs`; sweep G-P2-1; Step 21).
//!
//! [`payment_windows`] finds the two `PaymentWindowActor`s under the live
//! `SelectStyleSequence` (bounded class scan; they exist for the whole
//! scene and open once a side decided) and reads each one's side, state
//! (open, list, receipt), cursor, item count and per-item "selectable"
//! flag (what `payment_slots_refresh` stores every list frame: the game's
//! cursor step passes over the others) and its BM2D layer (the item clips'
//! owner). [`payment_jump`] moves a window's cursor to an item with the
//! game's own `payment_window_move_cursor` called in one frame (A6: each
//! step relights the old and new item and plays its move sound), after
//! re-validating the window, its list state and the plan; it stops as soon
//! as the cursor is on the target.
//!
//! Every offset and state number is derived
//! (`SignatureStore::derive_payment_window`); a miss leaves the calls
//! empty / `Unavailable`. Game thread; panic-contained like the rest of
//! `ui_tree`.

use std::sync::atomic::{AtomicBool, Ordering};

use crate::core::signatures::PaymentWindowLayout;
use crate::log_warn;
use crate::services::bm2d_api;

use super::component::GameTree;
use super::entry::stack_state;
use super::{current_sequence, discover, is_class, with_tree, ObjRef, UiClass, CTX};

/// Items a window holds.
const MAX_ITEMS: usize = 4;
/// `payment_window_move_cursor` kinds.
const KIND_UP: i32 = 3;
const KIND_DOWN: i32 = 4;

static JUMP_PANIC_WARNED: AtomicBool = AtomicBool::new(false);

/// One payment window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PaymentWindow {
    pub actor: ObjRef,
    /// The window's player (0 / 1).
    pub side: usize,
    /// Shown (state ≠ 0).
    pub open: bool,
    /// In the list state (cursor and START live).
    pub select: bool,
    /// In the PASELI receipt state (START closes).
    pub receipt: bool,
    /// Item index, -1 = return, -2 = nothing yet.
    pub cursor: i32,
    /// Per item: the game's cursor stops on it.
    pub selectable: Vec<bool>,
    /// The window layer's libafp id (clip reads).
    pub layer: Option<u32>,
}

fn layout() -> Option<PaymentWindowLayout> {
    CTX.get()?.payment
}

/// Whether the payment derivations resolved.
pub fn payment_available() -> bool {
    layout().is_some()
}

/// Whether instant cursor jumps are available (else the controller walks).
pub fn payment_jump_available() -> bool {
    layout().is_some_and(|l| l.move_fn.is_some())
}

fn actor_len(l: &PaymentWindowLayout) -> usize {
    [
        l.state_stack + 0x30,
        l.player + 4,
        l.layer + 8,
        l.types + 16,
        l.cursor + 4,
        l.slot_flag + MAX_ITEMS * l.slot_stride,
    ]
    .into_iter()
    .max()
    .unwrap_or(0)
}

fn read_window(t: &mut GameTree, actor: ObjRef, l: &PaymentWindowLayout) -> Option<PaymentWindow> {
    match t.object(actor.ptr(), actor_len(l)) {
        Some((n, UiClass::PaymentWindowActor)) if n == actor => {}
        _ => return None,
    }
    let p = actor.ptr();
    let state = stack_state(t, p + l.state_stack, l.state_cur, l.state_count)?;
    let side = usize::try_from(t.read_i32(p + l.player)?)
        .ok()
        .filter(|s| *s < 2)?;
    let begin = t.read_usize(p + l.types)?;
    let end = t.read_usize(p + l.types + 8)?;
    let count = end.checked_sub(begin)? / 4;
    if count > MAX_ITEMS {
        return None;
    }
    let mut selectable = Vec::with_capacity(count);
    for i in 0..count {
        selectable.push(t.read_u8(p + l.slot_flag + i * l.slot_stride)? != 0);
    }
    let layer_entry = t.read_usize(p + l.layer)?;
    Some(PaymentWindow {
        actor,
        side,
        open: state != 0,
        select: state == l.select_state,
        receipt: state == l.receipt_state,
        cursor: t.read_i32(p + l.cursor)?,
        selectable,
        layer: bm2d_api::pool_entry_layer_id(layer_entry),
    })
}

/// The live payment windows (empty off mode select or when the
/// derivations missed). Game thread.
pub fn payment_windows() -> Vec<PaymentWindow> {
    let Some(l) = layout() else {
        return Vec::new();
    };
    let Some(seq) = current_sequence() else {
        return Vec::new();
    };
    if !is_class(seq, UiClass::SelectStyleSequence) {
        return Vec::new();
    }
    discover(seq, UiClass::PaymentWindowActor)
        .into_iter()
        .filter_map(|a| with_tree(|t| read_window(t, a, &l)))
        .collect()
}

/// Why a cursor jump did not land.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaymentReject {
    Unavailable,
    /// The window is gone or not in its list state.
    NotSelecting,
    /// The planner refused the target (not an item the cursor stops on).
    BadTarget,
    /// The steps ran but the cursor is elsewhere (the game's own skip test
    /// disagreed with last frame's flags).
    Missed,
}

type MoveFn = unsafe extern "system" fn(usize, i32);

/// Move `actor`'s cursor to `target` with the game's own step routine,
/// `plan(cursor, target, selectable) -> (up, count)` steps at most, this
/// frame. `Ok(true)` when it moved there, `Ok(false)` when it already was
/// there. Game thread.
pub fn payment_jump(
    actor: ObjRef,
    target: i32,
    plan: impl Fn(i32, i32, &[bool]) -> Option<(bool, u32)>,
) -> Result<bool, PaymentReject> {
    let Some(l) = layout() else {
        return Err(PaymentReject::Unavailable);
    };
    let Some(f) = l.move_fn else {
        return Err(PaymentReject::Unavailable);
    };
    let read = || with_tree(|t| read_window(t, actor, &l));
    let Some(w) = read().filter(|w| w.select) else {
        return Err(PaymentReject::NotSelecting);
    };
    let Some((up, count)) = plan(w.cursor, target, &w.selectable) else {
        return Err(PaymentReject::BadTarget);
    };
    if count == 0 {
        return Ok(false);
    }
    let kind = if up { KIND_UP } else { KIND_DOWN };
    let r = std::panic::catch_unwind(|| {
        for _ in 0..count {
            // SAFETY: `payment_window_move_cursor(PaymentWindowActor*, int)`
            // resolved by signature and cross-checked against the window's
            // onUpdate (player, cursor, types reads; its one call site); the
            // actor re-validated (vtable, list state, item count ≤ 4) just
            // above; each call bounds the cursor by the type list itself;
            // game thread, between the game's updates.
            unsafe {
                let mv: MoveFn = std::mem::transmute(f);
                mv(actor.ptr(), kind);
            }
            match read() {
                Some(w) if w.select && w.cursor != target => {}
                _ => break,
            }
        }
    });
    if r.is_err() {
        if !JUMP_PANIC_WARNED.swap(true, Ordering::Relaxed) {
            log_warn!("UiTree: panic contained in a payment cursor jump");
        }
        return Err(PaymentReject::Unavailable);
    }
    match read() {
        Some(w) if w.cursor == target => Ok(true),
        _ => Err(PaymentReject::Missed),
    }
}
