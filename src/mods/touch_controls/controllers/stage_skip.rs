//! The stage-skip overlay (design R53, §4.7 `stage_skip.rs`).
//!
//! `StageSkipPanel::OnStart` (0x194a20 @20260915) builds one `GridPanel`
//! holding, in order, a `VirtualSelectBox` (the stage stepper: LEFT /
//! RIGHT step the target stage while it is the current child) and two
//! `VirtualButton`s — "cancel" (back, event 8) then "skip" (go; selectable
//! only while a later stage exists). None has geometry; the visuals are
//! clips of `stage_skip_root` (`skip_stage_usr`, `button_l_usr`,
//! `button_r_usr`; `song_select_clips::Kind::StageSkip`).
//!
//! - a tap on the stepper's left / right half selects the stepper and
//!   presses LEFT / RIGHT;
//! - a tap on "skip" / "cancel" selects that button and presses START;
//! - each press only when the selection landed exactly on its child (a
//!   disabled "skip" makes `find_nearest_valid` fall back to a neighbour,
//!   whose START must not run);
//! - a tap off the panel, a right click (`right_click_back`) or a
//!   two-finger tap = pinpad 7 (back).
//!
//! Buttons go through the real route (dispatcher → View → the panel).

use crate::log_info;
use crate::services::touch_input::gesture::SecondaryBy;
use crate::services::touch_input::{self, TouchEvent};
use crate::services::ui_tree::{self, NodeRef, UiClass};

use super::super::actuation::{ActuationCmd, ActuationQueue, AfterCond, GridTarget, MenuButton};
use super::super::attribution;
use super::overlay_logic::{self as logic, Area, SkipHit};
use super::song_select_clips::{self as clips, Kind};
use super::FrameContext;

const BACK_PINPAD_KEY: usize = 7;
const MAX_CONTACTS: usize = 4;

/// The panel as read now: the grid, the stepper and the two buttons
/// `(index, node)`, and the three clip rects.
struct LiveSkip {
    grid: NodeRef,
    stepper: Option<(usize, NodeRef)>,
    back: Option<(usize, NodeRef)>,
    go: Option<(usize, NodeRef)>,
    rects: [Option<Area>; 3],
}

fn read(panel: NodeRef, now_ms: u64) -> Option<LiveSkip> {
    let grid = ui_tree::children(panel)
        .into_iter()
        .find(|c| ui_tree::class_of(*c) == UiClass::GridPanel)?;
    let items = ui_tree::grid_children(grid)?;
    let stepper = items
        .iter()
        .find(|i| i.class == UiClass::VirtualSelectBox)
        .map(|i| (i.index, i.node));
    let mut vbs = items
        .iter()
        .filter(|i| i.class == UiClass::VirtualButton)
        .map(|i| (i.index, i.node));
    let back = vbs.next();
    let go = vbs.next();
    let rects = clips::with_cache(|c| {
        c.targets(
            Kind::StageSkip,
            [clips::SKIP_STEPPER, clips::SKIP_GO, clips::SKIP_BACK],
            now_ms,
        )
    })
    .unwrap_or([None; 3]);
    Some(LiveSkip {
        grid,
        stepper,
        back,
        go,
        rects,
    })
}

fn hit(l: &LiveSkip, at: (f64, f64)) -> SkipHit {
    let [stepper, go, back] = l.rects;
    logic::skip_hit(stepper, go, back, at)
}

fn hit_rect(l: &LiveSkip, h: SkipHit) -> Option<Area> {
    let [stepper, go, back] = l.rects;
    match h {
        SkipHit::Stepper { .. } => stepper,
        SkipHit::Go => go,
        SkipHit::Back => back,
        SkipHit::Nothing | SkipHit::Outside => None,
    }
}

#[derive(Default)]
pub struct StageSkipOverlay {
    contacts: Vec<(u32, Option<Area>)>,
}

impl StageSkipOverlay {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn reset(&mut self) {
        self.contacts.clear();
    }

    pub fn highlight(&self) -> Option<(f32, f32, f32, f32)> {
        self.contacts
            .iter()
            .rev()
            .find_map(|(_, r)| *r)
            .map(|r| (r.0 as f32, r.1 as f32, r.2 as f32, r.3 as f32))
    }

    fn end(&mut self, contact: u32) -> bool {
        let seen = self.contacts.iter().any(|(c, _)| *c == contact);
        self.contacts.retain(|(c, _)| *c != contact);
        seen
    }

    pub fn on_event(
        &mut self,
        panel: NodeRef,
        ev: &TouchEvent,
        ctx: &FrameContext,
        out: &mut ActuationQueue,
    ) {
        match *ev {
            TouchEvent::Down { contact, at, .. } => {
                self.end(contact);
                if self.contacts.len() >= MAX_CONTACTS {
                    self.contacts.remove(0);
                }
                let at = (f64::from(at.x), f64::from(at.y));
                let rect = read(panel, ctx.now_ms).and_then(|l| hit_rect(&l, hit(&l, at)));
                self.contacts.push((contact, rect));
            }
            TouchEvent::Tap { contact, at } => {
                if self.end(contact) {
                    self.tap(panel, (f64::from(at.x), f64::from(at.y)), ctx, out);
                }
            }
            TouchEvent::DragStart { contact, .. } | TouchEvent::LongPress { contact, .. } => {
                if let Some(c) = self.contacts.iter_mut().find(|(c, _)| *c == contact) {
                    c.1 = None;
                }
            }
            TouchEvent::DragEnd { contact, .. }
            | TouchEvent::Swipe { contact, .. }
            | TouchEvent::Cancel { contact } => {
                self.end(contact);
            }
            TouchEvent::Secondary { at, by } => {
                if by == SecondaryBy::RightClick && !super::super::right_click_back() {
                    return;
                }
                back(at.x, ctx, out);
            }
            _ => {}
        }
    }

    fn tap(
        &mut self,
        panel: NodeRef,
        at: (f64, f64),
        ctx: &FrameContext,
        out: &mut ActuationQueue,
    ) {
        let Some(l) = read(panel, ctx.now_ms) else {
            return trace(format_args!("tap ignored (panel grid not found)"));
        };
        let h = hit(&l, at);
        let (child, button) = match h {
            SkipHit::Outside => return back(at.0 as f32, ctx, out),
            SkipHit::Nothing => return trace(format_args!("tap on the panel, no target")),
            SkipHit::Stepper { right } => (
                l.stepper,
                if right {
                    MenuButton::Right
                } else {
                    MenuButton::Left
                },
            ),
            SkipHit::Go => (l.go, MenuButton::Start),
            SkipHit::Back => (l.back, MenuButton::Start),
        };
        let Some((index, child)) = child else {
            return trace(format_args!("tap ignored ({:?} has no grid child)", h));
        };
        let Some(side) = attribution::attribute(ctx.sides, None, at.0 as f32) else {
            return;
        };
        let Some(id) = out.push_tracked(ActuationCmd::GridSelect {
            target: GridTarget {
                grid: l.grid,
                index,
                child,
            },
        }) else {
            return;
        };
        out.push(ActuationCmd::After {
            id,
            when: AfterCond::Landed,
            then: Box::new(ActuationCmd::MenuPulse { side, button }),
        });
        trace(format_args!("P{} {:?} -> {:?}", side + 1, h, button));
    }
}

fn back(x: f32, ctx: &FrameContext, out: &mut ActuationQueue) {
    let Some(side) = attribution::attribute(ctx.sides, None, x) else {
        return;
    };
    out.push(ActuationCmd::PinpadPulse {
        side,
        key: BACK_PINPAD_KEY,
    });
    trace(format_args!("back (P{} pinpad 7)", side + 1));
}

fn trace(args: std::fmt::Arguments) {
    if touch_input::log_input() && !touch_input::redacted() {
        log_info!("TouchControls: stage-skip {}", args);
    }
}
