//! Dan break time (design R58): the screen between the stages of a dan
//! course (`BreakTimeSequence`).
//!
//! Its dispatcher (research A §3.5): `{UP, DOWN}` → 0x10; the option panel
//! (when enabled) gets the event first; long START (0x40) → 0x12 = toggle
//! the option panel; 0x10 closes it; START (on release, not long) closes the
//! window = continue. So, by [`options_logic::break_time_plan`]:
//!
//! - panel closed: a tap = START press + release (continue), at most one
//!   per side every [`START_INTERVAL_MS`]; a long press = START held 700 ms
//!   (opens the options);
//! - panel open: everything goes to the shared options handling
//!   ([`OptionsOverlay`]) — rows, values, tabs; a tap off the forms / right
//!   click / two-finger tap = pinpad 7, which this dispatcher reads as code
//!   0x10 (ten-key 7) = close the panel.
//!
//! The option panel is found by a pointer scan of the live sequence
//! (`ui_tree::discover`), no offset. Traces carry no coordinates.

use crate::log_info;
use crate::services::touch_input::{self, ShapeSet, TouchEvent};
use crate::services::ui_tree::{self, NodeRef, UiClass};

use super::super::actuation::{ActuationCmd, ActuationQueue, MenuButton};
use super::super::attribution;
use super::options::{self, OptionsOverlay};
use super::options_logic::{self as logic, BreakAction, BreakInput};
use super::{Controller, FrameContext};

/// START held by a long press (the game's options toggle needs ≥ 500 ms).
const LONG_PRESS_START_MS: u32 = 700;
/// Minimum time between two continue STARTs of one side.
pub const START_INTERVAL_MS: u64 = 500;

const CLOSED_SHAPES: ShapeSet = ShapeSet {
    drag: false,
    long_press: true,
    swipe: false,
    double_tap: false,
    two_finger_tap: false,
};

#[derive(Default)]
pub struct BreakTime {
    options: OptionsOverlay,
    /// The option panel was open at the last tick.
    open: bool,
    last_start: [Option<u64>; 2],
}

impl BreakTime {
    pub fn new() -> Self {
        Self::default()
    }
}

/// The live sequence when it is a BreakTimeSequence.
fn sequence() -> Option<NodeRef> {
    ui_tree::current_sequence().filter(|s| ui_tree::is_class(*s, UiClass::BreakTimeSequence))
}

/// The sequence's option panel and whether it is open.
fn panel() -> Option<(NodeRef, bool)> {
    let p = ui_tree::discover(sequence()?, UiClass::OptionPanel)
        .into_iter()
        .next()?;
    Some((p, ui_tree::visible(p)))
}

fn trace(args: std::fmt::Arguments) {
    if touch_input::log_input() && !touch_input::redacted() {
        log_info!("TouchControls: break-time {}", args);
    }
}

impl Controller for BreakTime {
    fn name(&self) -> &'static str {
        "break-time"
    }

    fn accepts(&self, _scene: i32, _ctx: &FrameContext) -> bool {
        sequence().is_some()
    }

    fn on_event(&mut self, ev: &TouchEvent, ctx: &mut FrameContext, out: &mut ActuationQueue) {
        let (panel, open) = match panel() {
            Some((p, o)) => (Some(p), o),
            None => (None, false),
        };
        if open != self.open {
            self.options.reset();
            self.open = open;
        }
        let (input, x) = match *ev {
            TouchEvent::Tap { at, .. } => (BreakInput::Tap, at.x),
            TouchEvent::LongPress { at, .. } => (BreakInput::LongPress, at.x),
            TouchEvent::Secondary { at, .. } => (BreakInput::Secondary, at.x),
            _ => {
                if let (true, Some(p)) = (open, panel) {
                    self.options.on_event(p, ev, ctx, out);
                }
                return;
            }
        };
        match logic::break_time_plan(open, input) {
            BreakAction::Options => {
                if let Some(p) = panel {
                    self.options.on_event(p, ev, ctx, out);
                }
            }
            BreakAction::Continue => {
                let Some(side) = attribution::attribute(ctx.sides, None, x) else {
                    return;
                };
                let Some(last) = self.last_start.get_mut(side) else {
                    return;
                };
                if last.is_some_and(|t| ctx.now_ms.saturating_sub(t) < START_INTERVAL_MS) {
                    return trace(format_args!("START ignored (too soon)"));
                }
                *last = Some(ctx.now_ms);
                out.push(ActuationCmd::MenuPulse {
                    side,
                    button: MenuButton::Start,
                });
                trace(format_args!("tap: P{} START (continue)", side + 1));
            }
            BreakAction::HoldStart => {
                let Some(side) = attribution::attribute(ctx.sides, None, x) else {
                    return;
                };
                out.push(ActuationCmd::MenuHold {
                    side,
                    button: MenuButton::Start,
                    ms: LONG_PRESS_START_MS,
                });
                trace(format_args!(
                    "long press: P{} START hold (options)",
                    side + 1
                ));
            }
            BreakAction::Ignore => {}
        }
    }

    fn tick(&mut self, _now_ms: u64, _ctx: &mut FrameContext, _out: &mut ActuationQueue) {
        let open = panel().is_some_and(|(_, o)| o);
        if open != self.open {
            self.options.reset();
            self.open = open;
            trace(format_args!(
                "option panel {}",
                if open { "open" } else { "closed" }
            ));
        }
    }

    fn shapes(&self) -> ShapeSet {
        if self.open {
            options::SHAPES
        } else {
            CLOSED_SHAPES
        }
    }

    fn highlight(&self) -> Option<(f32, f32, f32, f32)> {
        if self.open {
            self.options.highlight()
        } else {
            None
        }
    }

    fn reset(&mut self) {
        self.options.reset();
        self.open = false;
        self.last_start = [None; 2];
    }
}
