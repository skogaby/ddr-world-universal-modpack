//! Tap-to-advance (design R20): on the safe screens of
//! [`gates::advance_accepts`] a tap anywhere is START for the attributed
//! side (the only entered human side, else the screen half).
//!
//! One START per side at a time: a tap is dropped while that side still
//! has a menu press held or queued in `input_manager`, or within
//! [`START_INTERVAL_MS`] of the previous one, so a double click or IR
//! flutter never skips the following screen.

use crate::log_info;
use crate::services::battle_net;
use crate::services::input_manager;
use crate::services::touch_input::{self, TouchEvent};

use super::super::actuation::{ActuationCmd, ActuationQueue, MenuButton};
use super::super::{attribution, gates};
use super::{Controller, FrameContext};

/// Minimum time between two STARTs of one side.
pub const START_INTERVAL_MS: u64 = 500;

#[derive(Default)]
pub struct Advance {
    /// Per side: when its last START was queued.
    last_start_ms: [Option<u64>; 2],
}

impl Advance {
    pub fn new() -> Self {
        Self::default()
    }
}

impl Controller for Advance {
    fn name(&self) -> &'static str {
        "advance"
    }

    fn accepts(&self, scene: i32, ctx: &FrameContext) -> bool {
        // START would give the battle search up.
        gates::advance_accepts(scene, ctx.sides)
            && battle_net::status() != battle_net::Status::Searching
    }

    fn on_event(&mut self, ev: &TouchEvent, ctx: &mut FrameContext, out: &mut ActuationQueue) {
        let TouchEvent::Tap { at, .. } = *ev else {
            return;
        };
        let Some(side) = attribution::attribute(ctx.sides, None, at.x) else {
            return;
        };
        let Some(last) = self.last_start_ms.get_mut(side) else {
            return;
        };
        let recent = last.is_some_and(|t| ctx.now_ms.saturating_sub(t) < START_INTERVAL_MS);
        if recent || !input_manager::menu_requests_idle(side) {
            if touch_input::log_input() {
                log_info!(
                    "TouchControls: advance tap dropped (P{} START still in flight)",
                    side + 1
                );
            }
            return;
        }
        if out.push(ActuationCmd::MenuPulse {
            side,
            button: MenuButton::Start,
        }) {
            *last = Some(ctx.now_ms);
        }
    }

    fn reset(&mut self) {
        self.last_start_ms = [None; 2];
    }
}
