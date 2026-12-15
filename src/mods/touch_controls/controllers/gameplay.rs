//! Gameplay gestures (design R30–R32, §4.3 gameplay.rs): during a song a
//! horizontal swipe is Quick Restart (left, pinpad 1) or Quick Fail (right,
//! pinpad 3) while `quick-restart-or-fail` is enabled, and a double-tap on
//! the right / left half is Training Mode's fast-forward (9) / rewind (7)
//! while `training-mode` is enabled. With the opt-in "Lane Cover Gestures"
//! row (`gameplay_lane_gestures`, sweep G-P2-6) a vertical swipe holds menu
//! UP / DOWN and a two-finger tap (or a right click) pulses START for the
//! side — stock gameplay reads those only as `CoverActor`'s cover move /
//! toggle (the menu-button mirrors), and no modpack listener acts on them
//! in gameplay (the mod menu reads them only while open). Hi-speed (menu
//! LEFT / RIGHT) is not mapped: horizontal swipes are taken. Every other
//! touch is dropped; no feedback is drawn. The training pad (A / RESET / B)
//! is the router's (`training_pad`), not this controller's.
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
use crate::services::touch_input::gesture::Direction;
use crate::services::touch_input::{self, ShapeSet, TouchEvent};
use crate::types::scenes::scene;

use super::super::actuation::{ActuationCmd, ActuationQueue, MenuButton};
use super::gameplay_logic::{self, Action, GameplayGates, GameplayGestures, Gesture, SwipeDir};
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
            Action::CoverMove { side, up } => (
                side,
                ActuationCmd::MenuHold {
                    side,
                    button: if up { MenuButton::Up } else { MenuButton::Down },
                    ms: gameplay_logic::COVER_MOVE_HOLD_MS,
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
            TouchEvent::Tap { .. } => self.state.on_tap(),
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
            swipe: s.swipe,
            double_tap: s.double_tap,
            two_finger_tap: s.two_finger_tap,
            ..ShapeSet::TAP_ONLY
        }
    }

    fn reset(&mut self) {
        self.state.reset();
    }
}
