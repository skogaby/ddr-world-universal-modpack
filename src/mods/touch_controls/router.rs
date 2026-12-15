//! The touch-controls router (design §4.3 "Router", R13, R14, R36).
//!
//! A `touch_input` consumer at priority [`PRIORITY`] — after the SMX
//! overlay, which claims its button presses on Down, so a contact the
//! overlay owns never arrives here. Per event, in order:
//!
//! 0. **Hot corners (R33, R70, R71):** [`corner::CornerHold`] observes
//!    every event that reaches the router, in every scene (incl. gameplay
//!    and e-amusement entry) and whether or not the menu is open; when an
//!    **upper** corner press has lasted 1 s the frame callback toggles the
//!    mod menu (`mod_menu::touch::toggle_from_touch`, the attributed side
//!    becoming the PLAYER SETTINGS default); a **lower-left / lower-right**
//!    press (armed only where [`gates::pads_allowed`] and the menu is
//!    closed) toggles the P1 / P2 touch pad ([`pad`]) and its contact is
//!    swallowed (the controller gets a Cancel, its Tap never arrives —
//!    sweep §4.7). In gameplay, while `training-mode` is enabled, the lower
//!    corners stay armed and toggle the training-marker pad
//!    ([`training_pad`], sweep G-P1-10) instead, swallowed the same way; a
//!    double-tap or two-finger tap on its keys never reaches the gameplay
//!    controller. A pending corner contact's `LongPress` is withheld from
//!    the controllers. The zones follow the visible canvas columns (SD
//!    crop).
//! 1. [`gates::gate`]: mod enabled → mod menu open → operator menu → scene
//!    known. While the
//!    menu is open every event of a contact that began while it was open
//!    (and every wheel / secondary click) goes to `mod_menu::touch` and
//!    nothing else (R34, R35); the router then requests the menu's shapes.
//!    **A menu open / close (by any means) orphans every contact** like a
//!    scene change and also clears the controllers, the frame's queue, a
//!    held grid rate and every queued menu press (R13). A scene change
//!    behind the open menu leaves the menu's contacts live.
//!    **While the ark's operator (TEST) menu runs** (any scene, polled per
//!    frame from `services::cabinet`) only its touch buttons
//!    ([`Operator`], R68 / R84: the SMX menu-button clusters), the menu's
//!    rows (R85) and its button hint lines (R91; a contact off the buttons
//!    that begins on a row or a hint) act: a
//!    contact that begins on one presses it on its Tap, every other touch is
//!    ignored, and the hot corners, the touch pads and the
//!    controllers are off. The menu's start and end orphan every contact
//!    like a scene change.
//! 2. Contact admission on Down: [`attribution::admit_contact`] (versus
//!    and e-amusement entry, [`gates::per_half_contacts`]: one contact per
//!    screen half; elsewhere one contact). An admitted
//!    contact is claimed and tracked with the scene epoch it began in.
//! 3. **Scene orphaning (R13):** every scene change bumps the epoch, clears
//!    the controllers' state, the frame's queued commands and every queued
//!    `input_manager` menu press. Later events of a contact that began
//!    before the change (a Tap is only emitted one lift grace after the
//!    finger left) are ignored here. `touch_input::cancel_all` is not
//!    used: it would also release contacts the SMX overlay owns.
//! 4. The touch pads' widgets (private, R41) and the training pad's come
//!    after the controller's in the frame's widget list, so they win the hit
//!    test; a pad tap goes to [`pad::Pad::on_widget`] /
//!    [`training_pad::TrainingPad::on_widget`], never to the controller, and
//!    a touch pad key is never traced with its widget id.
//! 5. The UI diagnostics (operator `debug_tap_log`) see every admitted Down
//!    and its Tap, in every known scene, before controller selection; the
//!    feedback visuals ([`feedback`]) get a ripple for every admitted tap
//!    (menu taps too) and, after every delivered event and every frame, the
//!    press highlight of the active controller or the open mod menu.
//! 6. The active controller — the first of [`RouterState::controllers`]
//!    whose `accepts` holds — gets the event with the attributed sides
//!    (`stage_records::side_entered`, `multiplayer_bot::is_bot_side`).
//!
//! The frame callback (game thread, after the `touch_input` drain of the
//! same frame) re-selects the controller, pushes its gesture shapes to
//! `touch_input` when it changes, ticks it and drains the actuation queue.
//!
//! The router never calls into the mod menu while holding its own state
//! lock (a menu edit can disable touch-controls, which deactivates the
//! router).
//!
//! Traces (`log_input`) carry no coordinates (R41).

use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use crate::log_info;
use crate::mods::{custom_resolution, mod_menu, multiplayer_bot};
use crate::services::touch_input::coords::PresentMode;
use crate::services::touch_input::{self, Claim, ShapeSet, TouchEvent};
use crate::services::{cabinet, input_manager, scene_manager, stage_records};
use crate::types::scenes::scene;

use super::actuation::{ActuationQueue, Executor};
use super::attribution::{self, SideState};
use super::controllers::advance::Advance;
use super::controllers::break_time::BreakTime;
use super::controllers::entry::Entry;
use super::controllers::gameplay::Gameplay;
use super::controllers::language::Language;
use super::controllers::mode_select::ModeSelect;
use super::controllers::operator::Operator;
use super::controllers::pixel_drag;
use super::controllers::results::Results;
use super::controllers::song_select::SongSelect;
use super::controllers::{Controller, FrameContext};
use super::corner::{CornerHold, Zones};
use super::diagnostics;
use super::feedback;
use super::gates::{self, Gate};
use super::pad::{Pad, PadConfig};
use super::pad_logic;
use super::training_pad::TrainingPad;
use super::widgets;
use super::widgets_logic::{WidgetContacts, WidgetId, WidgetList};

// The pure gate table spells scene ids as literals; pin the named ones.
const _: () = assert!(gates::WARNING_SPLASH == scene::WARNING_SPLASH);
const _: () = assert!(gates::TITLE_SCREEN == scene::TITLE_SCREEN);
const _: () = assert!(gates::ATTRACT_DEMO == scene::ATTRACT_DEMO);
const _: () = assert!(gates::RESULTS_DETAIL == scene::RESULTS_DETAIL);
const _: () = assert!(gates::FINAL_RESULTS == scene::FINAL_RESULTS);
const _: () = assert!(gates::EAM_EXIT == scene::EAM_EXIT);
const _: () = assert!(gates::THANK_YOU == scene::THANK_YOU);
const _: () = assert!(gates::LANGUAGE_SELECT == scene::LANGUAGE_SELECT);
const _: () = assert!(gates::GAMEPLAY == scene::GAMEPLAY);
// The SD crop's visible columns, as the pad layout assumes them.
const _: () = assert!(pad_logic::SAFE_X.0 == 160.0 && pad_logic::SAFE_X.1 == 1120.0);

/// After the SMX overlay (0), design R36.
pub const PRIORITY: i32 = 100;
/// Contacts tracked at once (touch_input tracks 16).
const MAX_CONTACTS: usize = 16;

static ACTIVE: AtomicBool = AtomicBool::new(false);
static CONSUMER_ID: AtomicUsize = AtomicUsize::new(usize::MAX);
static CALLBACKS_REGISTERED: AtomicBool = AtomicBool::new(false);
/// Canonical scene mirror (-1 = unknown).
static SCENE: AtomicI32 = AtomicI32::new(-1);
/// Bumped on every scene change.
static EPOCH: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Copy, Debug)]
struct Live {
    contact: u32,
    epoch: u64,
    half: usize,
}

struct RouterState {
    controllers: Vec<Box<dyn Controller>>,
    /// Index of the controller selected at the last frame.
    active: Option<usize>,
    contacts: Vec<Live>,
    /// The epoch the controllers' state belongs to.
    epoch: u64,
    queue: ActuationQueue,
    shapes: ShapeSet,
    corner: CornerHold,
    /// `mod_menu::is_open()` as of the last [`RouterState::sync_epoch`].
    menu_open: bool,
    /// The active controller's widgets as drawn this frame (R42).
    widgets: WidgetList,
    /// Contacts that began on a widget.
    widget_contacts: WidgetContacts,
    /// The per-side touch pads (R70).
    pad: Pad,
    /// The training-marker pads (gameplay; G-P1-10).
    training_pad: TrainingPad,
    /// Where the hot corners are (updated every frame).
    zones: Zones,
    /// The operator-menu buttons (R68 / R84).
    operator: Operator,
    /// The ark's operator (TEST) menu runs (as of the last frame).
    operator_on: bool,
    /// The contact (and its epoch) a DragEnd just closed: the recognizer
    /// may follow that DragEnd with the same contact's Swipe (a dragged
    /// contact that was also a swipe; gameplay's lane drags, R94).
    drag_ended: Option<(u32, u64)>,
}

impl RouterState {
    fn new(pad: PadConfig) -> Self {
        Self {
            // Gameplay first: its accept check is a scene compare, song
            // select's walks the UI tree.
            controllers: vec![
                Box::new(Gameplay::new()),
                Box::new(Advance::new()),
                Box::new(Results::new()),
                Box::new(Entry::new()),
                Box::new(ModeSelect::new()),
                Box::new(Language::new()),
                Box::new(SongSelect::new()),
                Box::new(BreakTime::new()),
            ],
            active: None,
            contacts: Vec::new(),
            epoch: EPOCH.load(Ordering::Acquire),
            queue: ActuationQueue::new(),
            shapes: ShapeSet::TAP_ONLY,
            corner: CornerHold::default(),
            menu_open: mod_menu::is_open(),
            widgets: WidgetList::new(),
            widget_contacts: WidgetContacts::default(),
            pad: Pad::new(pad),
            training_pad: TrainingPad::new(),
            zones: Zones::FULL,
            operator: Operator::new(),
            operator_on: false,
            drag_ended: None,
        }
    }

    /// Follow the operator menu's start / end: both orphan every contact
    /// and drop every queued press, like a scene change.
    fn sync_operator(&mut self, on: bool) {
        if on == self.operator_on {
            return;
        }
        self.operator_on = on;
        self.reset();
        self.corner.reset();
        self.operator.reset();
        pixel_drag::release_all("operator menu");
        input_manager::clear_menu_requests();
        if touch_input::log_input() {
            log_info!(
                "TouchControls: operator menu {} -> contacts orphaned",
                if on { "active" } else { "closed" }
            );
        }
    }

    /// Apply a scene change or a mod-menu open / close seen since the last
    /// call: both orphan every contact.
    fn sync_epoch(&mut self) {
        let epoch = EPOCH.load(Ordering::Acquire);
        let menu_open = mod_menu::is_open();
        if epoch == self.epoch && menu_open == self.menu_open {
            return;
        }
        let toggled = menu_open != self.menu_open;
        if !toggled && menu_open {
            // A scene change behind the open menu: the menu outlives scenes,
            // so its contacts stay live (re-stamped); the controllers'
            // per-screen state still goes.
            self.epoch = epoch;
            for c in self.controllers.iter_mut() {
                c.reset();
            }
            self.queue.clear();
            self.active = None;
            self.widgets.clear();
            self.widget_contacts.clear();
            widgets::clear_press();
            self.pad.on_reset();
            self.training_pad.on_reset();
            for l in self.contacts.iter_mut() {
                l.epoch = epoch;
            }
            return;
        }
        self.epoch = epoch;
        self.menu_open = menu_open;
        self.reset();
        if toggled {
            self.corner.reset();
            pixel_drag::release_all("mod menu toggled");
            input_manager::clear_menu_requests();
            mod_menu::touch::reset();
            if touch_input::log_input() {
                log_info!(
                    "TouchControls: mod menu {} -> contacts orphaned",
                    if menu_open { "opened" } else { "closed" }
                );
            }
        }
    }

    /// The router's gate, with the menu state this router last synced.
    fn gate(&self) -> Gate {
        gates::gate(
            ACTIVE.load(Ordering::Acquire),
            self.menu_open,
            self.operator_on,
            SCENE.load(Ordering::Acquire),
        )
    }

    /// Feed the corner detector (every event, before any gate).
    fn observe_corner(&mut self, ev: &TouchEvent) {
        match *ev {
            TouchEvent::Down { contact, at, .. } => {
                self.corner
                    .down(contact, at.x, at.y, &self.zones, touch_input::now_ms())
            }
            TouchEvent::LongPress { .. } => {}
            _ => {
                if let Some(contact) = ev.contact() {
                    self.corner.end(contact);
                }
            }
        }
    }

    fn reset(&mut self) {
        for c in self.controllers.iter_mut() {
            c.reset();
        }
        self.contacts.clear();
        self.drag_ended = None;
        self.queue.clear();
        self.active = None;
        self.widgets.clear();
        self.widget_contacts.clear();
        widgets::clear_press();
        self.pad.on_reset();
        self.training_pad.on_reset();
    }

    /// A fired pad corner: the contact is the corner's now — the active
    /// controller sees it cancelled and its later events go nowhere.
    fn swallow(&mut self, contact: u32) {
        let Some(i) = self.contacts.iter().position(|l| l.contact == contact) else {
            return;
        };
        let live = self.contacts.get(i).is_some_and(|l| l.epoch == self.epoch);
        self.contacts.swap_remove(i);
        if let Some(id) = self.widget_contacts.end(contact) {
            widgets::release(id);
            return;
        }
        if !live {
            return;
        }
        let gate = self.gate();
        deliver(self, &TouchEvent::Cancel { contact }, gate, side_state());
    }

    fn select(&self, scene: i32, ctx: &FrameContext) -> Option<usize> {
        self.controllers.iter().position(|c| c.accepts(scene, ctx))
    }
}

static STATE: Mutex<Option<RouterState>> = Mutex::new(None);

/// Start routing (mod enable). Registers the consumer; the frame and scene
/// callbacks are registered once and gated on the active flag.
pub fn activate(pad: PadConfig) {
    if let Ok(mut s) = STATE.lock() {
        *s = Some(RouterState::new(pad));
    }
    SCENE.store(scene_manager::current_scene(), Ordering::Release);
    ACTIVE.store(true, Ordering::Release);
    if !CALLBACKS_REGISTERED.swap(true, Ordering::AcqRel) {
        scene_manager::on_scene_change(Box::new(on_scene_change));
        input_manager::on_frame(Arc::new(on_frame));
    }
    if CONSUMER_ID.load(Ordering::Acquire) == usize::MAX {
        let id = touch_input::register_consumer(PRIORITY, on_touch);
        CONSUMER_ID.store(id, Ordering::Release);
    }
}

/// Stop routing (mod disable): remove the consumer, drop all state and
/// every queued menu press.
pub fn deactivate() {
    ACTIVE.store(false, Ordering::Release);
    let id = CONSUMER_ID.swap(usize::MAX, Ordering::AcqRel);
    if id != usize::MAX {
        touch_input::remove_consumer(id);
    }
    if let Ok(mut s) = STATE.lock() {
        *s = None;
    }
    widgets::publish(&WidgetList::new(), false);
    // Dropping the controllers released any held grid; make sure.
    pixel_drag::release_all("mod disabled");
    touch_input::set_shapes(ShapeSet::TAP_ONLY);
    input_manager::clear_menu_requests();
}

/// Scene callback (game thread, before the next scene is built).
fn on_scene_change(_prev: i32, next: i32) {
    SCENE.store(next, Ordering::Release);
    EPOCH.fetch_add(1, Ordering::AcqRel);
    // The old scene's grids still exist here: hand a held rate back now.
    pixel_drag::release_all("scene change");
    if ACTIVE.load(Ordering::Acquire) {
        input_manager::clear_menu_requests();
    }
}

fn side_state() -> SideState {
    let mut s = SideState::default();
    for side in 0..2 {
        s.entered[side] = stage_records::side_entered(side).unwrap_or(false);
        s.bot[side] = multiplayer_bot::is_bot_side(side);
    }
    s
}

fn closes(ev: &TouchEvent) -> bool {
    matches!(
        ev,
        TouchEvent::Tap { .. }
            | TouchEvent::DragEnd { .. }
            | TouchEvent::Swipe { .. }
            | TouchEvent::Cancel { .. }
    )
}

/// The consumer (game thread, from the touch_input drain).
fn on_touch(ev: &TouchEvent) -> Claim {
    if !ACTIVE.load(Ordering::Acquire) {
        return Claim::Pass;
    }
    let (claim, to_menu) = {
        let Ok(mut guard) = STATE.lock() else {
            return Claim::Pass;
        };
        let Some(st) = guard.as_mut() else {
            return Claim::Pass;
        };
        route(st, ev)
    };
    // Outside the router lock (see the module doc).
    if to_menu {
        mod_menu::touch::on_touch(ev);
        feedback::set_highlight(mod_menu::touch::highlight());
    }
    claim
}

/// Route one event; the bool = forward it to the mod menu.
fn route(st: &mut RouterState, ev: &TouchEvent) -> (Claim, bool) {
    st.sync_epoch();
    // No hot corner while the operator menu runs.
    if !st.operator_on {
        st.observe_corner(ev);
    }
    let gate = st.gate();
    if gate == Gate::MenuOpen {
        return route_menu(st, ev);
    }
    if gate == Gate::Operator {
        return (route_operator(st, ev), false);
    }

    match *ev {
        TouchEvent::Down { contact, at, .. } => {
            let Gate::Scene(_) = gate else {
                trace_ignored("Down", gate);
                return (Claim::Pass, false);
            };
            let sides = side_state();
            let mut halves = [false; 2];
            for l in &st.contacts {
                if let Some(h) = halves.get_mut(l.half) {
                    *h = true;
                }
            }
            let Gate::Scene(scene) = gate else {
                return (Claim::Pass, false);
            };
            if st.contacts.len() >= MAX_CONTACTS
                || !attribution::admit_contact(
                    gates::per_half_contacts(scene, sides.is_versus()),
                    halves,
                    at.x,
                )
            {
                trace_ignored("Down (second contact)", gate);
                return (Claim::Pass, false);
            }
            st.contacts.push(Live {
                contact,
                epoch: st.epoch,
                half: attribution::half(at.x),
            });
            if let Gate::Scene(scene) = gate {
                diagnostics::on_touch(ev, scene);
            }
            // R42: the active controller's widgets come before its game
            // targets.
            if let Some(id) = st.widgets.hit(at.x, at.y).map(|w| w.id) {
                if st.widget_contacts.down(contact, id) {
                    widgets::press(id);
                    trace_widget("pressed", id);
                }
                return (Claim::Claimed, false);
            }
            deliver(st, ev, gate, sides);
            (Claim::Claimed, false)
        }
        _ => {
            if !live_event(st, ev) {
                return (Claim::Pass, false);
            }
            if let Gate::Scene(scene) = gate {
                if matches!(ev, TouchEvent::Tap { .. }) {
                    diagnostics::on_touch(ev, scene);
                }
                feedback::on_event(ev, scene);
                let sides = side_state();
                if let Some(id) = ev.contact().and_then(|c| st.widget_contacts.widget_of(c)) {
                    widget_event(st, ev, id, scene, sides);
                } else if on_training_pad(st, ev) {
                    trace_ignored("gesture on the training pad", gate);
                } else if let TouchEvent::LongPress { contact, .. } = *ev {
                    // A hot-corner hold in progress is not a long press.
                    if !st.corner.is_pending(contact) {
                        deliver(st, ev, gate, sides);
                    }
                } else {
                    deliver(st, ev, gate, sides);
                }
            } else {
                trace_ignored("event", gate);
            }
            (Claim::Pass, false)
        }
    }
}

/// A non-Down event: false when it belongs to a contact this router does
/// not track in the current epoch (began before the last scene change or
/// menu toggle, while gated, or was not admitted). Closing events drop the
/// contact.
fn live_event(st: &mut RouterState, ev: &TouchEvent) -> bool {
    // A Swipe right after its own contact's DragEnd (the recognizer emits
    // them back to back) belongs to that closed contact.
    let drag_ended = st.drag_ended.take();
    let Some(contact) = ev.contact() else {
        return true;
    };
    let Some(i) = st.contacts.iter().position(|l| l.contact == contact) else {
        return match (ev, drag_ended) {
            (TouchEvent::Swipe { .. }, Some((c, epoch))) if c == contact => epoch == st.epoch,
            _ => false,
        };
    };
    let live_epoch = st.contacts.get(i).map(|l| l.epoch);
    if closes(ev) {
        st.contacts.swap_remove(i);
        if let (TouchEvent::DragEnd { .. }, Some(epoch)) = (ev, live_epoch) {
            st.drag_ended = Some((contact, epoch));
        }
    }
    live_epoch == Some(st.epoch)
}

/// The mod menu is open: every contact that begins now is the menu's
/// (no per-half admission), as are wheel and secondary clicks (R34, R35).
fn route_menu(st: &mut RouterState, ev: &TouchEvent) -> (Claim, bool) {
    match *ev {
        TouchEvent::Down { contact, at, .. } => {
            if st.contacts.len() >= MAX_CONTACTS {
                return (Claim::Pass, false);
            }
            st.contacts.push(Live {
                contact,
                epoch: st.epoch,
                half: attribution::half(at.x),
            });
            (Claim::Claimed, true)
        }
        _ => {
            let live = live_event(st, ev);
            if live {
                feedback::on_event(ev, SCENE.load(Ordering::Acquire));
            }
            (Claim::Pass, live)
        }
    }
}

/// The operator menu runs: a contact that begins on one of its buttons
/// presses it on its Tap (R68); one that begins on a menu row moves the
/// cursor there / presses ENTER on its Tap (R85, the buttons first); every
/// other touch is ignored.
fn route_operator(st: &mut RouterState, ev: &TouchEvent) -> Claim {
    match *ev {
        TouchEvent::Down { contact, at, .. } => {
            if st.contacts.len() >= MAX_CONTACTS {
                return Claim::Pass;
            }
            let Some(id) = st.widgets.hit(at.x, at.y).map(|w| w.id) else {
                if !st.operator.row_down(contact, at.x, at.y) {
                    trace_ignored("Down", Gate::Operator);
                    return Claim::Pass;
                }
                st.contacts.push(Live {
                    contact,
                    epoch: st.epoch,
                    half: attribution::half(at.x),
                });
                return Claim::Claimed;
            };
            if !st.widget_contacts.down(contact, id) {
                return Claim::Pass;
            }
            st.contacts.push(Live {
                contact,
                epoch: st.epoch,
                half: attribution::half(at.x),
            });
            widgets::press(id);
            trace_widget("pressed", id);
            Claim::Claimed
        }
        _ => {
            if !live_event(st, ev) || !closes(ev) {
                return Claim::Pass;
            }
            let Some(contact) = ev.contact() else {
                return Claim::Pass;
            };
            if st.operator.owns_contact(contact) {
                let tapped = matches!(ev, TouchEvent::Tap { .. });
                let RouterState {
                    operator, queue, ..
                } = st;
                operator.row_end(contact, tapped, touch_input::now_ms(), queue);
                return Claim::Pass;
            }
            let Some(id) = st.widget_contacts.end(contact) else {
                return Claim::Pass;
            };
            widgets::release(id);
            if matches!(ev, TouchEvent::Tap { .. })
                && st.widgets.get(id).is_some()
                && Operator::owns(id)
            {
                trace_widget("tapped", id);
                let RouterState {
                    operator, queue, ..
                } = st;
                operator.on_widget(id, touch_input::now_ms(), queue);
            } else {
                trace_widget("released", id);
            }
            Claim::Pass
        }
    }
}

fn deliver(st: &mut RouterState, ev: &TouchEvent, gate: Gate, sides: SideState) {
    let Gate::Scene(scene) = gate else {
        return;
    };
    let mut ctx = FrameContext {
        scene,
        sides,
        now_ms: touch_input::now_ms(),
    };
    let Some(i) = st.select(scene, &ctx) else {
        return;
    };
    let RouterState {
        controllers, queue, ..
    } = st;
    if let Some(c) = controllers.get_mut(i) {
        let ok = contain(|| c.on_event(ev, &mut ctx, queue));
        if !ok {
            c.reset();
        }
        feedback::set_highlight(c.highlight());
    }
}

/// An event of a contact that began on widget `id`: a Tap activates it
/// (`Controller::on_widget`, when the widget is still declared), any other
/// end only releases it; motion is swallowed.
fn widget_event(st: &mut RouterState, ev: &TouchEvent, id: WidgetId, scene: i32, sides: SideState) {
    if !closes(ev) {
        return;
    }
    if let Some(c) = ev.contact() {
        st.widget_contacts.end(c);
    }
    widgets::release(id);
    if !matches!(ev, TouchEvent::Tap { .. }) || st.widgets.get(id).is_none() {
        trace_widget("released", id);
        return;
    }
    if Pad::owns(id) {
        st.pad.on_widget(id, touch_input::now_ms());
        return;
    }
    if TrainingPad::owns(id) {
        st.training_pad.on_widget(id, touch_input::now_ms());
        return;
    }
    let mut ctx = FrameContext {
        scene,
        sides,
        now_ms: touch_input::now_ms(),
    };
    let Some(i) = st.select(scene, &ctx) else {
        return;
    };
    trace_widget("tapped", id);
    let RouterState {
        controllers, queue, ..
    } = st;
    if let Some(c) = controllers.get_mut(i) {
        if !contain(|| c.on_widget(id, &mut ctx, queue)) {
            c.reset();
        }
    }
}

/// A contactless double-tap or two-finger tap whose point is on a
/// training pad key: quick taps on the pad are not gameplay gestures.
fn on_training_pad(st: &RouterState, ev: &TouchEvent) -> bool {
    let at = match *ev {
        TouchEvent::DoubleTap { at } | TouchEvent::Secondary { at, .. } => at,
        _ => return false,
    };
    st.widgets
        .hit(at.x, at.y)
        .is_some_and(|w| TrainingPad::owns(w.id))
}

fn trace_widget(what: &str, id: WidgetId) {
    // Pad keys are never named (R41).
    if touch_input::log_input() && !touch_input::redacted() && !Pad::owns(id) {
        log_info!("TouchControls: widget #{} {}", id, what);
    }
}

static PANIC_WARNED: AtomicBool = AtomicBool::new(false);

/// Run a controller callback with panics contained (inside the state lock:
/// an unwind would poison it). A contained panic releases any held grid
/// rate (R54) and is logged once.
fn contain(f: impl FnOnce()) -> bool {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(()) => true,
        Err(_) => {
            if !PANIC_WARNED.swap(true, Ordering::Relaxed) {
                crate::log_warn!("TouchControls: panic contained in a controller");
            }
            pixel_drag::release_all("panic contained");
            false
        }
    }
}

/// Per frame (game thread, after the touch_input drain).
fn on_frame() {
    if !ACTIVE.load(Ordering::Acquire) {
        return;
    }
    let (toggle, highlight) = {
        let Ok(mut guard) = STATE.lock() else {
            return;
        };
        let Some(st) = guard.as_mut() else {
            return;
        };
        let toggle = frame(st);
        let highlight = match st.gate() {
            Gate::Scene(_) => st
                .active
                .and_then(|i| st.controllers.get(i))
                .and_then(|c| c.highlight()),
            Gate::Operator => st.operator.highlight(),
            _ => None,
        };
        (toggle, highlight)
    };
    // Outside the router lock (see the module doc).
    feedback::set_highlight(if mod_menu::is_open() {
        mod_menu::touch::highlight()
    } else {
        highlight
    });
    feedback::frame();
    if let Some(side) = toggle {
        if touch_input::log_input() {
            log_info!(
                "TouchControls: corner hold -> mod menu toggle (side {})",
                side + 1
            );
        }
        mod_menu::touch::toggle_from_touch(side);
    }
}

/// The frame's work under the router lock; returns the side of a fired
/// upper (mod-menu) corner hold.
fn frame(st: &mut RouterState) -> Option<usize> {
    st.sync_epoch();
    st.sync_operator(cabinet::test_menu_active());
    let gate = st.gate();
    let now = touch_input::now_ms();
    let scene = match gate {
        Gate::Scene(s) => Some(s),
        _ => None,
    };
    st.zones = Zones {
        visible_x: match custom_resolution::present_mode() {
            PresentMode::SdCrop => pad_logic::SAFE_X,
            PresentMode::Linear | PresentMode::SdLetterbox => (0.0, 1280.0),
        },
        pads: Pad::allowed(scene) || TrainingPad::allowed(scene),
    };
    if gate == Gate::Operator {
        st.corner.reset();
    } else if !st.zones.pads {
        st.corner.disarm_pads();
    }
    let selected = match gate {
        Gate::Scene(scene) => {
            let mut ctx = FrameContext {
                scene,
                sides: side_state(),
                now_ms: now,
            };
            let selected = st.select(scene, &ctx);
            st.widgets.clear();
            if let Some(c) = selected.and_then(|i| st.controllers.get_mut(i)) {
                let queue = &mut st.queue;
                if !contain(|| c.tick(now, &mut ctx, queue)) {
                    c.reset();
                }
                let list = &mut st.widgets;
                if !contain(|| c.widgets(&ctx, list)) {
                    list.clear();
                }
            }
            selected
        }
        Gate::Operator => {
            st.widgets.clear();
            let (scale, _) = st.pad.smx_look();
            st.operator.widgets(scale, &mut st.widgets);
            let RouterState {
                operator, queue, ..
            } = &mut *st;
            operator.rows_frame(now, queue);
            None
        }
        // Hidden while the mod menu is open (and with no controller).
        _ => {
            st.widgets.clear();
            None
        }
    };
    let private = {
        let RouterState {
            pad,
            training_pad,
            widgets,
            queue,
            zones,
            ..
        } = &mut *st;
        let sides = side_state();
        let private = pad.frame(scene, sides.bot, now, widgets, queue);
        training_pad.frame(scene, sides, zones.visible_x, now, widgets, queue);
        private
    };
    widgets::publish(&st.widgets, private);
    if selected != st.active {
        if let Some(old) = st.active.and_then(|i| st.controllers.get_mut(i)) {
            old.reset();
        }
        st.active = selected;
        if touch_input::log_input() {
            let name = selected
                .and_then(|i| st.controllers.get(i))
                .map_or("none", |c| c.name());
            log_info!("TouchControls: controller -> {}", name);
        }
    }
    let shapes = if gate == Gate::MenuOpen {
        mod_menu::touch::SHAPES
    } else {
        selected
            .and_then(|i| st.controllers.get(i))
            .map_or(ShapeSet::TAP_ONLY, |c| c.shapes())
    };
    if shapes != st.shapes {
        st.shapes = shapes;
        touch_input::set_shapes(shapes);
    }
    let mut menu_side = None;
    for fired in st.corner.poll(now) {
        match fired.corner.pad_side() {
            Some(side) => {
                if TrainingPad::allowed(scene) {
                    st.training_pad.toggle(side);
                } else {
                    st.pad.toggle(side);
                }
                st.swallow(fired.contact);
            }
            None => {
                if menu_side.is_none() {
                    menu_side =
                        Some(attribution::attribute(side_state(), None, fired.x).unwrap_or(0));
                }
            }
        }
    }
    if !st.queue.is_empty() {
        Executor::drain(&mut st.queue);
    }
    menu_side
}

fn trace_ignored(what: &str, gate: Gate) {
    if touch_input::log_input() {
        log_info!("TouchControls: {} ignored ({:?})", what, gate);
    }
}
