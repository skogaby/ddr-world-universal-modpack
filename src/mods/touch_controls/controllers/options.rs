//! The options overlay (design R50, §4.7 `options.rs`): song select's
//! OptionPanel overlay and the dan break-time option panel (R58), shared.
//!
//! The panel holds one `OptionForm` per playing side, each with one
//! wrapping vertical row `GridPanel` (the tab header `OptionTab`, the
//! option rows — native `OptionElement<T>` and modpack `custom_options`
//! rows alike). Every event is planned by [`options_logic`]:
//!
//! - a row tap selects the row on its form's grid with the game's
//!   `find_nearest_valid` (+ `options_scroll`'s tab-highlight sync);
//! - a tap on a value third presses LEFT / RIGHT for the **form's** side,
//!   behind the selection when the row was not current (only once the
//!   selection landed exactly on that row);
//! - a tap on a tab header (R82) jumps straight to that tab: the tab row is
//!   selected when needed, then (R93) the tab cursor is moved onto the tab
//!   with one call of the game's `move_cursor` (the executor's
//!   `OptionTabJump`; the tab's own update then runs the tab filter once,
//!   so no intermediate tab shows); when that is unavailable or refused,
//!   LEFT / RIGHT walk the tab cursor from the live tab
//!   ([`options_logic::tab_steps`]). The stock tab sound is not played by
//!   the direct move. The headers are the form
//!   layer's `<prefix>/tab_usr/tab<N>_usr/base_usr` clips and the live tab
//!   is the game's tab value, both from `custom_options`' tab-filter pass
//!   ([`custom_options::filter_hook::tab_strip`], per player side; a strip
//!   is used for the form whose screen half and grid its headers fit).
//!   Without a strip (no filter pass for that form) a tap on the tab row
//!   presses START (next tab) as before;
//! - a vertical drag or the mouse wheel over a form presses UP / DOWN for
//!   its side, one per row pitch — the game's own step, so `options_scroll`
//!   moves its window as for buttons;
//! - a tap off every form, a right click (when `right_click_back`) or a
//!   two-finger tap presses pinpad 7 = back (song select: the View closes
//!   the overlay; break time: ten-key 7 is code 0x10 = close the panel).
//!
//! Buttons go through the real route (dispatcher → View / break-time
//! handler → OptionPanel → the side's form), so the forms' own side checks,
//! the input lock and the panel's 0.3 s open gate all apply. Rows masked by
//! `options_scroll` are not effectively enabled and are never hit.
//!
//! Events of contacts whose Down this handler did not see (they began
//! before the overlay opened) are ignored.

use crate::log_info;
use crate::services::custom_options::filter_hook::{self, TAB_COUNT};
use crate::services::input_manager;
use crate::services::touch_input::gesture::SecondaryBy;
use crate::services::touch_input::{self, ShapeSet, TouchEvent};
use crate::services::ui_tree::{self, NodeRef, UiClass};

use super::super::actuation::{ActuationCmd, ActuationQueue, AfterCond, GridTarget, MenuButton};
use super::super::attribution;
use super::options_logic::{
    self as logic, Area, Form, OptionTap, Row, RowDrag, RowKind, TabHeader,
};
use super::FrameContext;

/// Pinpad key of "back".
const BACK_PINPAD_KEY: usize = 7;
/// Live contacts remembered.
const MAX_CONTACTS: usize = 4;

/// Shapes while an option panel owns input: drags (row steps) and the
/// two-finger back.
pub const SHAPES: ShapeSet = ShapeSet {
    drag: true,
    long_press: false,
    swipe: false,
    double_tap: false,
    two_finger_tap: true,
};

/// One form as read this event: the plan input and its grid's handles.
struct LiveForm {
    form: Form,
    grid: NodeRef,
    nodes: Vec<NodeRef>,
}

/// Read the forms under `panel` (game thread).
fn read_forms(panel: NodeRef) -> Vec<LiveForm> {
    let mut out = Vec::new();
    for f in ui_tree::children(panel) {
        if ui_tree::class_of(f) != UiClass::OptionForm {
            continue;
        }
        let Some(grid) = ui_tree::children(f)
            .into_iter()
            .find(|c| ui_tree::class_of(*c) == UiClass::GridPanel)
        else {
            continue;
        };
        let Some(area) = ui_tree::rect(grid).filter(|r| r.is_finite()) else {
            continue;
        };
        let area: Area = (area.x0, area.y0, area.x1, area.y1);
        let cur = ui_tree::grid_cur_index(grid);
        let items = ui_tree::grid_children(grid).unwrap_or_default();
        let mut rows = Vec::with_capacity(items.len());
        let mut nodes = Vec::with_capacity(items.len());
        for i in items.into_iter().filter(|i| i.rect.is_finite()) {
            rows.push(Row {
                index: i.index,
                rect: (i.rect.x0, i.rect.y0, i.rect.x1, i.rect.y1),
                kind: if i.class == UiClass::OptionTab {
                    RowKind::Tab
                } else {
                    RowKind::Value
                },
                visible: i.visible && i.enabled,
                current: cur == Some(i.index),
            });
            nodes.push(i.node);
        }
        let (tabs, active_tab) = tab_headers(area);
        out.push(LiveForm {
            form: Form {
                side: logic::form_side(area),
                area,
                rows,
                tabs,
                active_tab,
            },
            grid,
            nodes,
        });
    }
    out
}

/// The tab headers of the form whose row grid is `area`, and its live tab:
/// the first player side's strip whose six headers all fit the form.
fn tab_headers(area: Area) -> (Vec<TabHeader>, Option<u32>) {
    for side in 0..2u8 {
        let Some(strip) = filter_hook::tab_strip(side) else {
            continue;
        };
        let Ok(active) = u32::try_from(strip.active_tab) else {
            continue;
        };
        let mut tabs = Vec::with_capacity(TAB_COUNT as usize);
        for t in 1..=TAB_COUNT {
            let path = format!("{}/tab_usr/tab{}_usr/base_usr", strip.prefix, t);
            let Some(r) = ui_tree::clip_draw_rect(strip.layer, &path) else {
                break;
            };
            let r: Area = (r.x0, r.y0, r.x1, r.y1);
            if !logic::plausible_header(area, r) {
                break;
            }
            tabs.push((t as u32, r));
        }
        if tabs.len() == TAB_COUNT as usize && (1..=TAB_COUNT as u32).contains(&active) {
            return (tabs, Some(active));
        }
    }
    (Vec::new(), None)
}

fn plain_forms(live: &[LiveForm]) -> Vec<Form> {
    live.iter().map(|l| l.form.clone()).collect()
}

/// The handler (one per owning controller).
#[derive(Default)]
pub struct OptionsOverlay {
    /// Contacts whose Down was seen: where, and the pressed row's
    /// rectangle (cleared once the contact drags).
    contacts: Vec<(u32, (f64, f64), Option<Area>)>,
    /// The dragging contact, its form's side, the accumulator and pitch.
    drag: Option<(u32, usize, RowDrag, f64)>,
}

impl OptionsOverlay {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn reset(&mut self) {
        self.contacts.clear();
        self.drag = None;
    }

    fn seen(&self, contact: u32) -> bool {
        self.contacts.iter().any(|(c, _, _)| *c == contact)
    }

    fn end(&mut self, contact: u32) {
        self.contacts.retain(|(c, _, _)| *c != contact);
        if self.drag.is_some_and(|d| d.0 == contact) {
            self.drag = None;
        }
    }

    /// The row under a still-pressing contact (R37).
    pub fn highlight(&self) -> Option<(f32, f32, f32, f32)> {
        self.contacts
            .iter()
            .rev()
            .find_map(|(_, _, r)| *r)
            .map(|r| (r.0 as f32, r.1 as f32, r.2 as f32, r.3 as f32))
    }

    /// One event while `panel` (an OptionPanel) owns input.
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
                let live = read_forms(panel);
                let at = (f64::from(at.x), f64::from(at.y));
                let rect = live.iter().find_map(|l| {
                    l.form
                        .rows
                        .iter()
                        .rev()
                        .find(|r| r.visible && in_rect(r.rect, at))
                        .map(|r| r.rect)
                });
                self.contacts.push((contact, at, rect));
            }
            TouchEvent::Tap { contact, at } => {
                if !self.seen(contact) {
                    return;
                }
                self.end(contact);
                self.tap(panel, (f64::from(at.x), f64::from(at.y)), ctx, out);
            }
            TouchEvent::DragStart { contact, .. } => {
                let Some(c) = self.contacts.iter_mut().find(|(c, _, _)| *c == contact) else {
                    return;
                };
                c.2 = None;
                let at = c.1;
                let live = read_forms(panel);
                let forms = plain_forms(&live);
                self.drag = logic::form_at(&forms, at).and_then(|i| {
                    let f = forms.get(i)?;
                    ctx.sides
                        .is_human(f.side)
                        .then(|| (contact, f.side, RowDrag::new(), logic::row_pitch(&f.rows)))
                });
                if self.drag.is_none() {
                    trace(format_args!("drag ignored (not on a playing side's form)"));
                }
            }
            TouchEvent::Drag { contact, delta, .. } => {
                let Some((c, side, mut acc, pitch)) = self.drag else {
                    return;
                };
                if c != contact {
                    return;
                }
                let steps = acc.drag(f64::from(delta.1), pitch);
                self.drag = Some((c, side, acc, pitch));
                push_steps(out, side, steps);
            }
            TouchEvent::DragEnd { contact, .. }
            | TouchEvent::Swipe { contact, .. }
            | TouchEvent::Cancel { contact } => self.end(contact),
            TouchEvent::Wheel { at, rows } => {
                let live = read_forms(panel);
                let forms = plain_forms(&live);
                let at = (f64::from(at.x), f64::from(at.y));
                match logic::form_at(&forms, at).and_then(|i| forms.get(i)) {
                    Some(f) if ctx.sides.is_human(f.side) => {
                        push_steps(out, f.side, logic::wheel_steps(rows));
                    }
                    _ => trace(format_args!("wheel ignored (not over a form)")),
                }
            }
            TouchEvent::Secondary { at, by } => {
                if by == SecondaryBy::RightClick && !super::super::right_click_back() {
                    return;
                }
                self.back(at.x, ctx, out);
            }
            TouchEvent::LongPress { .. } | TouchEvent::HWheel { .. } => {}
            TouchEvent::DoubleTap { .. } => {}
        }
    }

    fn back(&mut self, x: f32, ctx: &FrameContext, out: &mut ActuationQueue) {
        let Some(side) = attribution::attribute(ctx.sides, None, x) else {
            return;
        };
        out.push(ActuationCmd::PinpadPulse {
            side,
            key: BACK_PINPAD_KEY,
        });
        trace(format_args!("back (P{} pinpad 7)", side + 1));
    }

    /// A tab header tap (R82 / R93): select the tab row when needed, then
    /// move the tab cursor onto `tab` behind it — directly, or `steps`
    /// (+ = RIGHT) presses. Refused while the form's side still has a
    /// press in flight (the live tab would be stale, and a press landing
    /// after the jump would move one tab further).
    #[allow(clippy::too_many_arguments)]
    fn tab_jump(
        &mut self,
        live: &[LiveForm],
        form: usize,
        index: usize,
        select: bool,
        (tab, steps): (u32, i32),
        ctx: &FrameContext,
        out: &mut ActuationQueue,
    ) {
        let Some(lf) = live.get(form) else {
            return;
        };
        let side = lf.form.side;
        if !ctx.sides.is_human(side) {
            return trace(format_args!("tap ignored (P{} not playing)", side + 1));
        }
        if !input_manager::menu_requests_idle(side) {
            return trace(format_args!(
                "tab tap ignored (P{} press in flight)",
                side + 1
            ));
        }
        let button = if steps > 0 {
            MenuButton::Right
        } else {
            MenuButton::Left
        };
        let count = steps.unsigned_abs().min(TAB_COUNT as u32);
        let tab_node = lf
            .form
            .rows
            .iter()
            .position(|r| r.index == index && r.kind == RowKind::Tab)
            .and_then(|i| lf.nodes.get(i).copied());
        let direct = ui_tree::option_tab_jump_available()
            .then_some(tab_node)
            .flatten();
        let walk = match direct {
            Some(node) => ActuationCmd::OptionTabJump {
                tab: node,
                side,
                target: tab,
                walk: steps.signum() * count as i32,
            },
            None if count == 1 => ActuationCmd::MenuPulse { side, button },
            None => ActuationCmd::MenuSteps {
                side,
                button,
                count,
            },
        };
        match select_row(lf, index, select, out) {
            Some(Some(id)) => {
                out.push(ActuationCmd::After {
                    id,
                    when: AfterCond::Landed,
                    then: Box::new(walk),
                });
            }
            Some(None) => return,
            None => {
                out.push(walk);
            }
        }
        trace(format_args!(
            "P{} tab {} -> {} ({})",
            side + 1,
            lf.form.active_tab.unwrap_or(0),
            tab,
            if direct.is_some() {
                "direct".to_string()
            } else {
                format!("{:?} x{}", button, count)
            }
        ));
    }

    fn tap(
        &mut self,
        panel: NodeRef,
        at: (f64, f64),
        ctx: &FrameContext,
        out: &mut ActuationQueue,
    ) {
        let live = read_forms(panel);
        let forms = plain_forms(&live);
        let plan = logic::plan_tap(&forms, at);
        let (form, index, select, then) = match plan {
            OptionTap::Outside => return self.back(at.0 as f32, ctx, out),
            OptionTap::Nothing => {
                let rows: Vec<String> = forms
                    .iter()
                    .flat_map(|f| f.rows.iter())
                    .take(48)
                    .map(|r| {
                        format!(
                            "{}:{:.0}-{:.0}{}",
                            r.index,
                            r.rect.1,
                            r.rect.3,
                            if r.visible { "" } else { "h" }
                        )
                    })
                    .collect();
                return trace(format_args!(
                    "tap on the form, no target (rows {})",
                    rows.join(" ")
                ));
            }
            OptionTap::Select { form, index } => (form, index, true, None),
            OptionTap::Step {
                form,
                index,
                select,
                right,
            } => (
                form,
                index,
                select,
                Some(if right {
                    MenuButton::Right
                } else {
                    MenuButton::Left
                }),
            ),
            OptionTap::Tab {
                form,
                index,
                select,
            } => (form, index, select, Some(MenuButton::Start)),
            OptionTap::TabJump {
                form,
                index,
                select,
                tab,
                steps,
            } => return self.tab_jump(&live, form, index, select, (tab, steps), ctx, out),
        };
        let Some(lf) = live.get(form) else {
            return;
        };
        let side = lf.form.side;
        if !ctx.sides.is_human(side) {
            return trace(format_args!("tap ignored (P{} not playing)", side + 1));
        }
        let selection = select_row(lf, index, select, out);
        if let Some(button) = then {
            let press = ActuationCmd::MenuPulse { side, button };
            match selection {
                Some(Some(id)) => {
                    out.push(ActuationCmd::After {
                        id,
                        when: AfterCond::Landed,
                        then: Box::new(press),
                    });
                }
                Some(None) => return,
                None => {
                    out.push(press);
                }
            }
        }
        trace(format_args!(
            "P{} row [{}]{} {:?}",
            side + 1,
            index,
            if select { " select" } else { "" },
            then
        ));
    }
}

/// Select row `index` of `lf`'s grid when `select`: `None` = not asked,
/// `Some(None)` = refused, `Some(Some(id))` = the tracked selection.
fn select_row(
    lf: &LiveForm,
    index: usize,
    select: bool,
    out: &mut ActuationQueue,
) -> Option<Option<u32>> {
    if !select {
        return None;
    }
    let child = lf
        .form
        .rows
        .iter()
        .position(|r| r.index == index)
        .and_then(|i| lf.nodes.get(i).copied());
    let Some(child) = child else {
        return Some(None);
    };
    let id = out.push_tracked(ActuationCmd::GridSelect {
        target: GridTarget {
            grid: lf.grid,
            index,
            child,
        },
    });
    if let Some(id) = id {
        out.push(ActuationCmd::After {
            id,
            when: AfterCond::Succeeded,
            then: Box::new(ActuationCmd::OptionsRowSelected { grid: lf.grid }),
        });
    }
    Some(id)
}

fn in_rect(r: Area, (x, y): (f64, f64)) -> bool {
    x >= r.0 && x < r.2 && y >= r.1 && y < r.3
}

/// `steps` row steps for `side` (+ = DOWN).
fn push_steps(out: &mut ActuationQueue, side: usize, steps: i32) {
    if steps == 0 {
        return;
    }
    let button = if steps > 0 {
        MenuButton::Down
    } else {
        MenuButton::Up
    };
    let count = steps.unsigned_abs();
    out.push(if count == 1 {
        ActuationCmd::MenuPulse { side, button }
    } else {
        ActuationCmd::MenuSteps {
            side,
            button,
            count,
        }
    });
    trace(format_args!("P{} {:?} x{}", side + 1, button, count));
}

fn trace(args: std::fmt::Arguments) {
    if touch_input::log_input() && !touch_input::redacted() {
        log_info!("TouchControls: options {}", args);
    }
}
