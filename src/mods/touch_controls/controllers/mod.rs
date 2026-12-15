//! Screen controllers (design §4.3 "Controllers").
//!
//! The router picks, per frame, the first controller whose
//! [`Controller::accepts`] is true for the current scene (at most one acts)
//! and hands it every event of contacts that began in this scene, with the
//! attributed sides in the [`FrameContext`]. A controller turns events into
//! [`ActuationCmd`](super::actuation::ActuationCmd)s; it never calls the
//! game itself. It declares the gesture shapes it wants recognized
//! ([`Controller::shapes`], pushed to `touch_input` when it becomes active)
//! and its mod-drawn widgets ([`Controller::widgets`], R42: hit-tested by
//! the router before the controller's game targets; a tap on one calls
//! [`Controller::on_widget`]).
//!
//! - `advance` — R20 tap-to-advance on the safe screens.
//! - `song_select` — R21 tap / decide on the wheel, R22–R24 / R28 wheel
//!   motion and shortcuts, R25–R27 difficulty / ten-key legend / folder
//!   windows (+ pure `song_select_logic`, `song_select_panels`,
//!   `wheel_math`; AFP clip reads in `song_select_clips`).
//! - `gameplay` — R30–R32 swipes / double-taps → the gameplay mods' pinpad
//!   keys (+ pure `gameplay_logic`).
//! - `options` — R50 the option panel's rows, values, tabs and back (song
//!   select delegates to it while its OptionPanel is the enabled overlay;
//!   + pure `options_logic`); `break_time` — R58 the dan break time
//!   (continue, long-press options, its option panel through `options`).
//! - `filter` — R51 the filter overlay; `stage_skip` — R53 the stage-skip
//!   overlay (both delegated from song select; + pure `overlay_logic`, which
//!   also holds R52's Sort bar area).
//! - `results` — R57 the stage-result detail: per-side START phases, tab
//!   headers / swipes / arrows, e-amusement send and graph type, the versus
//!   CONTINUE widget (+ pure `results_logic`).
//! - `mode_select` — R55 the mode panels (focus in the row / root grids,
//!   START for the side the game's decide rule would act for, the battle
//!   page while shown; + pure `mode_select_logic`) — while a payment
//!   window is open it hands everything to `payment` (R67 / R81: instant
//!   cursor jumps through the game's own step, tap-again buys once the live
//!   cursor sits on the item, return by tap-again, the PASELI receipt's
//!   own-half START; + pure `payment_logic`); `language` — R56 instant language jumps through
//!   the game's own `lang_select_switch`, walk fallback (+ pure
//!   `language_logic`). Both share the pure commit planner `select_taps`.
//! - `entry` — R60–R62 / R66 e-amusement entry: per-window steps (login
//!   cards, sign-up / transfer, agreement, advance steps, NOENTRY, the
//!   20250805 login prompt, the reader / 2D-code cancel; + pure
//!   `entry_logic`, the step table in `core::entry_steps`).
//! - `operator` — R68 / R84 the ark's operator (TEST) menu, in any scene:
//!   the SMX overlay's menu-button clusters (both sides) → P1 UP / DOWN /
//!   START, P2 LEFT / RIGHT (the ark's value change)
//!   (+ pure `operator_logic`). Not a [`Controller`]: the router runs it
//!   behind its own gate (`Gate::Operator`) instead of the scene list.

pub mod advance;
pub mod break_time;
pub mod entry;
pub mod entry_logic;
pub mod filter;
pub mod gameplay;
pub mod gameplay_logic;
pub mod keyboard_walk;
pub mod language;
pub mod language_logic;
pub mod mode_select;
pub mod mode_select_logic;
pub mod operator;
pub mod operator_hints_logic;
pub mod operator_logic;
pub mod operator_rows_logic;
pub mod options;
pub mod options_logic;
pub mod overlay_logic;
pub mod payment;
pub mod payment_logic;
pub mod pixel_drag;
pub mod pixel_drag_math;
pub mod region_walk;
pub mod results;
pub mod results_logic;
pub mod select_taps;
pub mod song_select;
pub mod song_select_clips;
pub mod song_select_logic;
pub mod song_select_panels;
pub mod song_select_special;
pub mod special_folders_logic;
pub mod stage_skip;
pub mod wheel_math;

use crate::services::touch_input::{ShapeSet, TouchEvent};

use super::actuation::ActuationQueue;
use super::attribution::SideState;

/// What a controller knows about the current frame.
#[derive(Clone, Copy, Debug)]
pub struct FrameContext {
    /// Canonical scene id (always ≥ 0 here).
    pub scene: i32,
    /// Entered / bot sides (`stage_records`, `multiplayer_bot`).
    pub sides: SideState,
    /// `touch_input::now_ms` clock.
    pub now_ms: u64,
}

pub use super::widgets_logic::{WidgetId, WidgetList};

pub trait Controller: Send {
    /// Short name for traces.
    fn name(&self) -> &'static str;
    /// Whether this controller owns touch on `scene` this frame.
    fn accepts(&self, scene: i32, ctx: &FrameContext) -> bool;
    /// One event of a contact that began in this scene (or a wheel /
    /// secondary click / double-tap).
    fn on_event(&mut self, ev: &TouchEvent, ctx: &mut FrameContext, out: &mut ActuationQueue);
    /// Once per frame while active (fling and multi-step pacing).
    fn tick(&mut self, _now_ms: u64, _ctx: &mut FrameContext, _out: &mut ActuationQueue) {}
    /// The gesture shapes to recognize while this controller is active.
    fn shapes(&self) -> ShapeSet {
        ShapeSet::TAP_ONLY
    }
    /// Mod-drawn tap targets for this frame (called after `tick`; the
    /// router draws them and hit-tests them first).
    fn widgets(&self, _ctx: &FrameContext, _out: &mut WidgetList) {}
    /// A tap on one of this controller's widgets (a contact that began and
    /// ended on it).
    fn on_widget(&mut self, _id: WidgetId, _ctx: &mut FrameContext, _out: &mut ActuationQueue) {}
    /// The drawn rectangle `(x0, y0, x1, y1)` of the element under a contact
    /// that is still a press (R37's press highlight; `feedback` holds it on
    /// screen ≥ 150 ms). `None` once it lifted, dragged or was cancelled.
    fn highlight(&self) -> Option<(f32, f32, f32, f32)> {
        None
    }
    /// Drop per-screen state (scene change, deactivation).
    fn reset(&mut self) {}
}
