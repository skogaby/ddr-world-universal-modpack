//! Gameplay gestures (design R30–R32, §4.3 gameplay.rs): during a song a
//! horizontal swipe is Quick Restart (left, pinpad 1) or Quick Fail (right,
//! pinpad 3) while `quick-restart-or-fail` is enabled, and a double-tap on
//! the right / left half is Training Mode's fast-forward (9) / rewind (7)
//! while `training-mode` is enabled. With the opt-in "Lane Cover Gestures"
//! row (`gameplay_lane_gestures`, sweep G-P2-6, R94) a vertical drag on a
//! player's half keeps that player's lane-cover edge under the finger
//! (`services::lane_cover` moves it through the game's own cover message,
//! inside the cover actor's update) and a two-finger tap (or a right click)
//! pulses START for the side — stock gameplay reads START only as
//! `CoverActor`'s show / hide toggle (the menu-button mirror), and no
//! modpack listener acts on it in gameplay (the mod menu reads it only
//! while open). A drag that starts more horizontal than vertical, or on a
//! side without a shown cover, is left to the swipes; a cover drag's own
//! closing Swipe is dropped. Hi-speed (menu LEFT / RIGHT) is not mapped:
//! horizontal swipes are taken. Every other touch is dropped; no feedback
//! is drawn. The training pad (A / RESET / B) is the router's
//! (`training_pad`), not this controller's.
//!
//! Active only in canonical GAMEPLAY (28) with the `gameplay_gestures`
//! setting on and at least one of the two mods enabled, or with the lane
//! gestures on; it requests only the shapes something acts on. The decisions — accept rule, shapes,
//! dispatch table, side rule (R32), the this-scene tap guard and the per-key
//! press interval — are the pure [`gameplay_logic`](super::gameplay_logic).
//!
//! The presses are `input_manager` pinpad pulses (the mod's enable already
//! declared pinpad injection), seen by the owning mods' listeners exactly
//! like a cabinet pinpad press; their guards (READY window, reset or scrub
//! in flight, course / session policy) and their score taint apply
//! unchanged. Stock gameplay reads no ten-key bits (A1: in the 20260915
//! decompilation the ten-key bits are read only by the results windows and
//! by the input dispatchers of song select, mode select and dan break
//! time), so a pulse here reaches only the modpack's listeners.

use crate::log_info;
use crate::mods::{quick_restart_or_fail, touch_controls, training_mode};
use crate::services::lane_cover;
use crate::services::touch_input::gesture::Direction;
use crate::services::touch_input::{self, ShapeSet, TouchEvent};
use crate::types::scenes::scene;

use super::super::actuation::{ActuationCmd, ActuationQueue, MenuButton};
use super::gameplay_logic::{
    self, Action, GameplayGates, GameplayGestures, Gesture, LaneDrags, LaneTarget, SwipeDir,
};
use super::{Controller, FrameContext};

const _: () = assert!(gameplay_logic::GAMEPLAY == scene::GAMEPLAY);

fn gates() -> GameplayGates {
    GameplayGates {
        gestures: touch_controls::gameplay_gestures(),
        quick_restart_or_fail: quick_restart_or_fail::is_enabled(),
        training: training_mode::is_enabled(),
        lane: touch_controls::gameplay_lane_gestures(),
    }
}

#[derive(Default)]
pub struct Gameplay {
    state: GameplayGestures,
    lane: LaneDrags,
}

impl Gameplay {
    pub fn new() -> Self {
        Self::default()
    }

    fn act(&mut self, gesture: Gesture, ctx: &FrameContext, out: &mut ActuationQueue) {
        let Some(action) = self
            .state
            .on_gesture(gesture, ctx.sides, gates(), ctx.now_ms)
        else {
            if touch_input::log_input() {
                log_info!("TouchControls: gameplay {:?} ignored", gesture);
            }
            return;
        };
        let (side, cmd) = match action {
            Action::Pinpad(p) => (
                p.side,
                ActuationCmd::PinpadPulse {
                    side: p.side,
                    key: p.key,
                },
            ),
            Action::CoverToggle { side } => (
                side,
                ActuationCmd::MenuPulse {
                    side,
                    button: MenuButton::Start,
                },
            ),
        };
        let queued = out.push(cmd);
        if touch_input::log_input() {
            log_info!(
                "TouchControls: gameplay {:?} -> P{} {:?}{}",
                gesture,
                side + 1,
                action,
                if queued { "" } else { " (queue full)" }
            );
        }
    }
}

impl Controller for Gameplay {
    fn name(&self) -> &'static str {
        "gameplay"
    }

    fn accepts(&self, scene: i32, _ctx: &FrameContext) -> bool {
        gameplay_logic::accepts(scene, gates())
    }

    fn on_event(&mut self, ev: &TouchEvent, ctx: &mut FrameContext, out: &mut ActuationQueue) {
        match *ev {
            TouchEvent::Down { contact, at, .. } => self.lane.on_down(contact, (at.x, at.y)),
            TouchEvent::Tap { contact, .. } => {
                self.lane.forget(contact);
                self.state.on_tap();
            }
            TouchEvent::DragStart { contact, at } => {
                let t = self.lane.on_drag_start(
                    contact,
                    (at.x, at.y),
                    ctx.sides,
                    gates(),
                    lane_cover::shown,
                );
                lane_target(t, "drag start");
            }
            TouchEvent::Drag { contact, at, .. } => {
                lane_target(self.lane.on_drag(contact, (at.x, at.y)), "");
            }
            TouchEvent::DragEnd { contact, .. } => {
                lane_target(self.lane.on_end(contact), "drag end");
            }
            TouchEvent::Cancel { contact } => {
                lane_target(self.lane.on_end(contact), "cancel");
                self.lane.forget(contact);
            }
            TouchEvent::Swipe { contact, .. } if self.lane.swallow_swipe(contact) => {
                if touch_input::log_input() {
                    log_info!("TouchControls: gameplay swipe closing a cover drag ignored");
                }
            }
            TouchEvent::Swipe { start, dir, .. } => {
                let dir = match dir {
                    Direction::Left => SwipeDir::Left,
                    Direction::Right => SwipeDir::Right,
                    Direction::Up => SwipeDir::Up,
                    Direction::Down => SwipeDir::Down,
                };
                self.act(
                    Gesture::Swipe {
                        dir,
                        start_x: start.x,
                    },
                    ctx,
                    out,
                );
            }
            TouchEvent::DoubleTap { at } => self.act(Gesture::DoubleTap { x: at.x }, ctx, out),
            TouchEvent::Secondary { at, .. } => {
                self.act(Gesture::TwoFingerTap { x: at.x }, ctx, out)
            }
            _ => {}
        }
    }

    fn shapes(&self) -> ShapeSet {
        let s = gameplay_logic::shapes(gates());
        ShapeSet {
            drag: s.drag,
            swipe: s.swipe,
            double_tap: s.double_tap,
            two_finger_tap: s.two_finger_tap,
            ..ShapeSet::TAP_ONLY
        }
    }

    fn reset(&mut self) {
        for side in self.lane.held_sides() {
            lane_cover::clear_target(side);
        }
        self.lane.reset();
        self.state.reset();
    }
}

/// Hand a lane event to the cover service (R94).
fn lane_target(t: Option<LaneTarget>, what: &str) {
    match t {
        Some(LaneTarget::Set { side, y }) => {
            lane_cover::set_target(side, y);
            if !what.is_empty() && touch_input::log_input() {
                log_info!(
                    "TouchControls: gameplay cover {} P{} y {:.0}",
                    what,
                    side + 1,
                    y
                );
            }
        }
        Some(LaneTarget::Clear { side }) => {
            lane_cover::clear_target(side);
            if touch_input::log_input() {
                log_info!("TouchControls: gameplay cover {} P{}", what, side + 1);
            }
        }
        None => {}
    }
}
