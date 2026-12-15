//! The operator (TEST) menu (design R68 / R84 / R85, E11; sweep G-P1-9):
//! while the ark's test menu runs — `services::cabinet::test_menu_active`,
//! in any scene — the SMX overlay's menu-button cluster (both sides, its
//! art, size and placement at the SMX overlay scale) presses P1 UP / DOWN /
//! START and P2 LEFT / RIGHT from either cluster (the ark menu's cursor /
//! ENTER and its only value change — `OperatorKey::press_side`), and the
//! menu's rows are tap targets. The router routes nothing else meanwhile
//! (`Gate::Operator`): no controller, hot corner or touch pad, no ripple.
//!
//! The clusters follow `touch_input`'s current canvas map (the SD crop's
//! visible columns) every frame (+ pure `operator_logic`: layout, ids,
//! Enter pacing). Presses reach the menu through `input_manager`'s
//! menu producer (the ark dispatcher seam; unavailable on the 20250805 ark,
//! whose field map is unverified — there the widgets and rows do nothing).
//!
//! **Rows (R85).** The clusters keep priority in the router's hit order.
//! Each frame the `services::ark_test_menu` snapshot (the current node, its
//! items and cursor, the texts the ark drew) becomes row targets through the
//! pure `operator_rows_logic` — the rects mapped from screen percent through
//! `CanvasMap::at_screen_percent` (the TEST menu letterboxes on SD outputs;
//! whether its text spans the whole back-buffer there is still to be checked
//! live), with generous column-wide bands. A tap on a row moves the cursor
//! there — a direct `itemCursor` write on the option pages / lamp check /
//! clock and (R90) on the Instance menus onto a row the capture proves
//! enabled (`operator_rows_logic::move_how`; re-checked by the service on
//! the ark thread, the Δ-step when the cursor did not arrive), otherwise
//! paced P1 UP / DOWN steps (one per processed ark frame, re-checked,
//! aborted when the game skips past the row) — and a
//! tap on the focused row (rested `SETTLE_MS`) presses P1 START through the
//! cluster's Enter pacing; `value` rows stay on the clusters' P2 LEFT /
//! RIGHT. YES / NO prompts: a tap chooses (P1 UP / DOWN), a tap on the
//! chosen one is START. The pressed row is the feedback highlight. Screens
//! the logic cannot derive keep the buttons only.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use crate::services::ark_test_menu::{self, Snapshot};
use crate::services::{input_manager, touch_input};
use crate::{log_info, log_warn};

use super::super::actuation::{ActuationCmd, ActuationQueue, MenuButton};
use super::operator_logic::{self as logic, OperatorKey, OperatorTaps};
use super::operator_rows_logic::{
    self as rows, MoveHow, Row, Screen, Step, Stepper, TapPlan, Target, Watch, WriteWatch,
};
use super::{WidgetId, WidgetList};

static LAYOUT_WARNED: AtomicBool = AtomicBool::new(false);
static ROWS_SEAM_WARNED: AtomicBool = AtomicBool::new(false);

/// Canvas pixels a column's band extends beyond its widest row.
const ROW_PAD: f32 = 12.0;

/// One row target this frame (canvas rects).
struct RowTarget {
    row: Row,
    rect: rows::Rect,
    band: rows::Rect,
}

/// A Δ-step in progress.
struct StepRun {
    node: usize,
    stepper: Stepper,
    /// A pulse was queued and not yet answered.
    in_flight: bool,
    /// The snapshot frame P1 was first seen idle after the pulse.
    idle_frame: Option<u64>,
}

#[derive(Default)]
pub struct Operator {
    taps: OperatorTaps,
    snap: Option<Arc<Snapshot>>,
    screen: Option<Screen>,
    targets: Vec<RowTarget>,
    /// The contact on a row: `(contact, target, node)`.
    pressed: Option<(u32, Target, usize)>,
    step: Option<StepRun>,
    /// A direct Instance-menu write in flight (R90).
    watch: Option<WriteWatch>,
    /// What has the focus (node, cursor, chosen choice) and since when.
    focus: Option<(usize, Option<usize>, Option<Target>)>,
    focus_since_ms: u64,
    /// The last logged `(node, rows, stops, capture)`.
    logged: (usize, usize, usize, bool),
}

fn button(key: OperatorKey) -> MenuButton {
    match key {
        OperatorKey::Up => MenuButton::Up,
        OperatorKey::Down => MenuButton::Down,
        OperatorKey::Left => MenuButton::Left,
        OperatorKey::Right => MenuButton::Right,
        OperatorKey::Enter => MenuButton::Start,
    }
}

fn to_item(i: &ark_test_menu::ItemInfo) -> rows::Item {
    rows::Item {
        label: i.label.clone(),
        x: i.x as f32,
        y: i.y as f32,
        centred: i.centred,
        action: i.action.clone(),
    }
}

fn to_drawn(d: &ark_test_menu::DrawnText) -> rows::Drawn {
    rows::Drawn {
        text: d.text.clone(),
        x: d.x,
        y: d.y,
        w: d.w,
        h: d.h,
        argb: d.argb,
    }
}

impl Operator {
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether `id` is one of the operator widgets.
    pub fn owns(id: WidgetId) -> bool {
        logic::decode_id(id).is_some()
    }

    /// Declare this frame's widgets at SMX overlay scale `scale` (nothing
    /// before the window is mapped).
    pub fn widgets(&self, scale: f32, out: &mut WidgetList) {
        let Some(map) = touch_input::canvas_map() else {
            return;
        };
        let cells = logic::layout(scale, map.visible_columns());
        match cells.is_empty() {
            false => logic::declare(&cells, out),
            true => {
                if !LAYOUT_WARNED.swap(true, Ordering::Relaxed) {
                    log_warn!(
                        "TouchControls: operator-menu buttons have no layout on this screen ({:?}) -- not shown",
                        map.present()
                    );
                }
            }
        }
    }

    /// A tap on operator widget `id` (still declared this frame).
    pub fn on_widget(&mut self, id: WidgetId, now: u64, out: &mut ActuationQueue) {
        let Some((_, key)) = logic::decode_id(id) else {
            return;
        };
        // A cluster press takes over from a row walk in progress.
        self.step = None;
        self.watch = None;
        let side = key.press_side();
        if !self
            .taps
            .accept(key, now, input_manager::menu_requests_idle(side))
        {
            if touch_input::log_input() {
                log_info!(
                    "TouchControls: operator {:?} dropped (P{} press in flight)",
                    key,
                    side + 1
                );
            }
            return;
        }
        out.push(ActuationCmd::MenuPulse {
            side,
            button: button(key),
        });
    }

    /// Per frame (operator gate): this frame's row targets and the Δ-step.
    pub fn rows_frame(&mut self, now: u64, out: &mut ActuationQueue) {
        self.targets.clear();
        if input_manager::menu_injection_state() == Some(false) {
            if !ROWS_SEAM_WARNED.swap(true, Ordering::Relaxed) {
                log_warn!(
                    "TouchControls: no menu-press seam on this ark -- operator-menu rows not tappable"
                );
            }
            self.step = None;
            self.watch = None;
            self.snap = None;
            return;
        }
        let snap = ark_test_menu::snapshot();
        self.snap = snap.clone();
        let Some(snap) = snap else {
            self.step = None;
            self.watch = None;
            self.screen = None;
            return;
        };
        let screen = rows::classify(&snap.node_type, &snap.name);
        self.screen = Some(screen);
        let items: Vec<rows::Item> = snap.items.iter().map(to_item).collect();
        let drawn: Option<Vec<rows::Drawn>> = snap
            .drawn
            .as_ref()
            .map(|d| d.iter().map(to_drawn).collect());
        let found = rows::rows(screen, &items, drawn.as_deref());
        if let Some(map) = touch_input::canvas_map() {
            let rects: Vec<rows::Rect> = found
                .iter()
                .map(|r| {
                    let a = map.at_screen_percent(r.rect.0, r.rect.1);
                    let b = map.at_screen_percent(r.rect.2, r.rect.3);
                    (a.x, a.y, b.x, b.y)
                })
                .collect();
            let bands = rows::bands(&rects, ROW_PAD);
            self.targets = found
                .into_iter()
                .zip(rects)
                .zip(bands)
                .map(|((row, rect), band)| RowTarget { row, rect, band })
                .collect();
        }
        let shape = (
            snap.node,
            self.targets.len(),
            self.targets.iter().filter(|t| t.row.enabled).count(),
            snap.drawn.is_some(),
        );
        if shape != self.logged {
            self.logged = shape;
            if touch_input::log_input() {
                log_info!(
                    "TouchControls: operator rows on {} ({:?}): {} ({} stops), draw capture {}",
                    snap.name,
                    screen,
                    shape.1,
                    shape.2,
                    if shape.3 { "on" } else { "off" }
                );
            }
        }
        let chosen = self
            .targets
            .iter()
            .find(|t| t.row.chosen)
            .map(|t| t.row.target);
        let focus = Some((snap.node, snap.cursor, chosen));
        if focus != self.focus {
            self.focus = focus;
            self.focus_since_ms = now;
        }
        self.tick_watch(&snap, now);
        self.tick_step(&snap, now, out);
    }

    /// A direct Instance-menu write: arrived, or the Δ-step instead.
    fn tick_watch(&mut self, snap: &Snapshot, now: u64) {
        let Some(w) = self.watch else {
            return;
        };
        match w.check(snap.node, snap.cursor, snap.frame) {
            Watch::Waiting => {}
            Watch::Arrived => {
                if touch_input::log_input() {
                    log_info!("TouchControls: operator row {} selected directly", w.target);
                }
                self.watch = None;
            }
            Watch::Gone => self.watch = None,
            Watch::Missed => {
                self.watch = None;
                log_info!(
                    "TouchControls: operator row {} not written -- stepping there instead",
                    w.target
                );
                self.start_step(snap, w.target, now);
            }
        }
    }

    fn tick_step(&mut self, snap: &Snapshot, now: u64, out: &mut ActuationQueue) {
        let Some(run) = self.step.as_mut() else {
            return;
        };
        if run.node != snap.node {
            log_info!("TouchControls: operator row walk ended (screen changed)");
            self.step = None;
            return;
        }
        let ready = if !run.in_flight {
            true
        } else if !input_manager::menu_requests_idle(0) {
            run.idle_frame = None;
            false
        } else {
            match run.idle_frame {
                None => {
                    run.idle_frame = Some(snap.frame);
                    false
                }
                Some(f) => snap.frame > f,
            }
        };
        if !ready {
            return;
        }
        let Some(cursor) = snap.cursor else {
            self.step = None;
            return;
        };
        match run.stepper.next(cursor, now) {
            Step::Pulse { down } => {
                out.push(ActuationCmd::MenuPulse {
                    side: 0,
                    button: if down {
                        MenuButton::Down
                    } else {
                        MenuButton::Up
                    },
                });
                run.in_flight = true;
                run.idle_frame = None;
            }
            Step::Done => {
                if touch_input::log_input() {
                    log_info!(
                        "TouchControls: operator row walk reached row {}",
                        run.stepper.target()
                    );
                }
                self.step = None;
            }
            Step::Abort(why) => {
                log_info!(
                    "TouchControls: operator row walk to row {} stopped at {} ({:?})",
                    run.stepper.target(),
                    cursor,
                    why
                );
                self.step = None;
            }
        }
    }

    fn target_at(&self, x: f32, y: f32) -> Option<&RowTarget> {
        let rects: Vec<rows::Rect> = self.targets.iter().map(|t| t.rect).collect();
        let bands: Vec<rows::Rect> = self.targets.iter().map(|t| t.band).collect();
        rows::hit(&rects, &bands, x, y).and_then(|i| self.targets.get(i))
    }

    /// A contact began at `(x, y)` off the clusters: true (claim it) when
    /// it is on a row.
    pub fn row_down(&mut self, contact: u32, x: f32, y: f32) -> bool {
        let Some(node) = self.snap.as_ref().map(|s| s.node) else {
            return false;
        };
        let Some(target) = self.target_at(x, y).map(|t| t.row.target) else {
            return false;
        };
        self.pressed = Some((contact, target, node));
        true
    }

    /// Whether `contact` is on a row.
    pub fn owns_contact(&self, contact: u32) -> bool {
        self.pressed.is_some_and(|(c, _, _)| c == contact)
    }

    /// The row contact ended (`tapped` = a Tap).
    pub fn row_end(&mut self, contact: u32, tapped: bool, now: u64, out: &mut ActuationQueue) {
        let Some((c, target, node)) = self.pressed else {
            return;
        };
        if c != contact {
            return;
        }
        self.pressed = None;
        if !tapped {
            return;
        }
        let Some(snap) = self.snap.clone() else {
            return;
        };
        let Some(t) = self
            .targets
            .iter()
            .find(|t| t.row.target == target)
            .filter(|_| snap.node == node)
        else {
            if touch_input::log_input() {
                log_info!(
                    "TouchControls: operator row {:?} gone before its tap",
                    target
                );
            }
            return;
        };
        let row = t.row.clone();
        let settled = now.saturating_sub(self.focus_since_ms) >= rows::SETTLE_MS;
        let plan = rows::plan_tap(&row, snap.cursor, settled);
        if touch_input::log_input() {
            log_info!(
                "TouchControls: operator row {:?} on {} (cursor {:?}) -> {:?}",
                target,
                snap.name,
                snap.cursor,
                plan
            );
        }
        match plan {
            TapPlan::Enter => {
                self.step = None;
                self.watch = None;
                if self.taps.accept(
                    OperatorKey::Enter,
                    now,
                    input_manager::menu_requests_idle(0),
                ) {
                    out.push(ActuationCmd::MenuPulse {
                        side: 0,
                        button: MenuButton::Start,
                    });
                }
            }
            TapPlan::Move(i) => self.move_to(&snap, &row, i, now),
            TapPlan::Choose(yes) => {
                self.step = None;
                self.watch = None;
                out.push(ActuationCmd::MenuPulse {
                    side: 0,
                    button: if yes {
                        MenuButton::Up
                    } else {
                        MenuButton::Down
                    },
                });
            }
            TapPlan::Nothing => {}
        }
    }

    fn move_to(&mut self, snap: &Snapshot, row: &Row, index: usize, now: u64) {
        self.step = None;
        self.watch = None;
        let Some(screen) = self.screen else {
            return;
        };
        match (rows::move_how(screen, row), screen) {
            (MoveHow::Write, Screen::Write) => {
                if !ark_test_menu::request_cursor(snap.node, index) {
                    log_warn!("TouchControls: operator cursor write unavailable -- tap ignored");
                }
            }
            (MoveHow::Write, _) => {
                let label = snap.items.get(index).map(|i| i.label.as_str());
                match label {
                    Some(l) if ark_test_menu::request_menu_cursor(snap.node, index, l) => {
                        self.watch = Some(WriteWatch {
                            node: snap.node,
                            target: index,
                            frame: snap.frame,
                        });
                    }
                    _ => self.start_step(snap, index, now),
                }
            }
            (MoveHow::Step, _) => self.start_step(snap, index, now),
            (MoveHow::Nothing, _) => {}
        }
    }

    fn start_step(&mut self, snap: &Snapshot, index: usize, now: u64) {
        self.step = snap.cursor.and_then(|c| {
            Stepper::new(c, index, snap.count, now).map(|stepper| StepRun {
                node: snap.node,
                stepper,
                in_flight: false,
                idle_frame: None,
            })
        });
    }

    /// The pressed row's rect (the feedback highlight), canvas.
    pub fn highlight(&self) -> Option<(f32, f32, f32, f32)> {
        let (_, target, _) = self.pressed?;
        self.targets
            .iter()
            .find(|t| t.row.target == target && t.row.enabled)
            .map(|t| t.rect)
    }

    pub fn reset(&mut self) {
        self.taps.reset();
        self.pressed = None;
        self.step = None;
        self.watch = None;
        self.targets.clear();
        self.snap = None;
        self.focus = None;
    }
}
