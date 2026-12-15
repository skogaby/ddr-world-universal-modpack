//! The training-marker pad (sweep G-P1-10) — the decisions are in
//! [`super::training_pad_logic`].
//!
//! Owned by the router (game thread). While `training-mode` is enabled the
//! lower hot corners stay armed in canonical GAMEPLAY and call
//! [`TrainingPad::toggle`] instead of the touch pad's (`pad`, never in
//! gameplay); the fired contact is swallowed, so the gameplay controller
//! never sees it as a swipe or a tap. Per frame: applies the show / hide
//! rule (hidden and forgotten outside gameplay), appends the shown pads'
//! widgets to the frame's widget list and paces the queued keys into
//! pinpad pulses for the presser (`pad_logic::ActionPacer`, 200 ms apart).
//! Training Mode's own listener does the rest — in-song gate, loop-latched
//! gate with its hint toast, markers, score taint.
//!
//! No feedback ripples are drawn in gameplay (`feedback`); the keys' own
//! pressed flash is the only visual.

use crate::log_info;
use crate::mods::training_mode;
use crate::services::touch_input;

use super::actuation::{ActuationCmd, ActuationQueue};
use super::attribution::SideState;
use super::pad_logic::{ActionPacer, PadAction};
use super::training_pad_logic::{self as logic, TrainingKey, TrainingPadState};
use super::widgets_logic::{Body, Label, WidgetId, WidgetList, WidgetSpec};

fn art(key: TrainingKey) -> (Body, Label) {
    match key {
        TrainingKey::A => (Body::Key, Label::A),
        TrainingKey::Reset => (Body::Secondary, Label::Reset),
        TrainingKey::B => (Body::Key, Label::B),
    }
}

#[derive(Default)]
pub struct TrainingPad {
    state: TrainingPadState,
    pacers: [ActionPacer; 2],
    /// The last frame's facts (the corner toggle decides against them).
    allowed: bool,
    sides: SideState,
    /// Per corner: the presser while shown.
    shown: [Option<usize>; 2],
}

impl TrainingPad {
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether the training pad (and the lower corners) may act on `scene`
    /// (the router's gated scene).
    pub fn allowed(scene: Option<i32>) -> bool {
        logic::allowed(scene, training_mode::is_enabled())
    }

    /// Scene change / mod-menu toggle: the pads hide and their keys go.
    pub fn on_reset(&mut self) {
        self.state.reset();
        self.shown = [None; 2];
        for p in self.pacers.iter_mut() {
            p.clear();
        }
    }

    /// Once per frame (router, game thread).
    pub fn frame(
        &mut self,
        scene: Option<i32>,
        sides: SideState,
        visible_x: (f32, f32),
        now: u64,
        list: &mut WidgetList,
        out: &mut ActuationQueue,
    ) {
        self.allowed = Self::allowed(scene);
        self.sides = sides;
        let shown = self.state.update(self.allowed, sides);
        for (corner, presser) in shown.iter().enumerate() {
            let was = self.shown.get(corner).copied().flatten();
            if was.is_some() && presser.is_none() {
                if let Some(p) = self.pacers.get_mut(corner) {
                    p.clear();
                }
                if touch_input::log_input() {
                    log_info!("TouchControls: training pad {} hidden", corner + 1);
                }
            }
            let Some(side) = *presser else {
                continue;
            };
            for (key, rect) in logic::layout(corner, visible_x) {
                let (body, label) = art(key);
                list.push(
                    WidgetSpec::new(logic::widget_id(corner, key), rect, body, label)
                        .for_side(side),
                );
            }
            if let Some(PadAction::Pinpad(key)) =
                self.pacers.get_mut(corner).and_then(|p| p.poll(now))
            {
                out.push(ActuationCmd::PinpadPulse { side, key });
            }
        }
        self.shown = shown;
    }

    /// Whether `id` is one of the training pad's widgets.
    pub fn owns(id: WidgetId) -> bool {
        logic::decode_id(id).is_some()
    }

    /// A tap on training pad widget `id` (still declared this frame).
    pub fn on_widget(&mut self, id: WidgetId, now: u64) {
        let Some((corner, key)) = logic::decode_id(id) else {
            return;
        };
        if self.shown.get(corner).copied().flatten().is_none() {
            return;
        }
        let queued = self
            .pacers
            .get_mut(corner)
            .is_some_and(|p| p.push(PadAction::Pinpad(key.pinpad()), now));
        if touch_input::log_input() {
            log_info!(
                "TouchControls: training pad {} -> pinpad {}{}",
                corner + 1,
                key.pinpad(),
                if queued { "" } else { " (dropped)" }
            );
        }
    }

    /// Lower hot corner `corner` (0 = left) fired in gameplay.
    pub fn toggle(&mut self, corner: usize) {
        let shown = self.state.toggle(corner, self.allowed, self.sides);
        if touch_input::log_input() {
            log_info!(
                "TouchControls: corner hold -> training pad {} {}",
                corner + 1,
                if shown { "on" } else { "off" }
            );
        }
    }
}
