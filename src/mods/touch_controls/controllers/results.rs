//! Stage-result detail (design R57, §4.7 results.rs; coverage sweep
//! G-P1-11, G-P2-4) — the decision table is in [`super::results_logic`].
//!
//! Reads (game thread, at most every [`REFRESH_MS`] and at every Down /
//! Tap): the live `ResultSequence`'s state and its two `result::WindowActor`s
//! (`ui_tree::result_screen`), each window's tab bar (`ui_tree::
//! result_tabs`: index, header GridPanel + its `TabHeader`s, the current
//! tab's class), and the result root layer's clips (found by its children
//! `tab_%dp_usr` / `eamu_%dp_usr`, no offset): the tab arrows
//! `tab_%dp_usr/button_l_usr` / `button_r_usr`, the e-amusement "send now"
//! clip `eamu_%dp_usr` while shown, the side's `window_%dp_usr` (the
//! GraphTab body when the tab has no usable rect of its own).
//!
//! Acts: START (`MenuPulse`, one per side in flight, ≥ 500 ms apart, as
//! tap-to-advance), a tab jump (`ActuationCmd::ResultTab` → the game's own
//! `result_window_move_side`), tab steps / scrolls (`MenuPulse` LEFT /
//! RIGHT / UP / DOWN, ≥ 150 ms apart per side), pinpad 1 / 5 (≥ 300 ms
//! apart per side), and the versus CONTINUE widget (bottom centre, tab
//! phase only) = START.
//!
//! Degradation: `ui_tree::result_available()` false or the state
//! unreadable → [`Phase::Unknown`] = v1 (single player: tap anywhere =
//! START; versus: nothing). Missing clips only drop their targets.
//! Traces carry no coordinates (R41 never applies here, but the rule is
//! kept).

use crate::log_info;
use crate::services::touch_input::{self, ShapeSet, TouchEvent};
use crate::services::ui_tree::{self, Rect as UiRect, ResultScreen, UiClass};
use crate::services::{bm2d_api, input_manager};

use super::super::actuation::{ActuationCmd, ActuationQueue, MenuButton};
use super::super::attribution;
use super::super::widgets_logic::{self as wl, Body, Label, WidgetId, WidgetList, WidgetSpec};
use super::results_logic::{self as logic, Action, Dir, Phase, SideTargets};
use super::{Controller, FrameContext};

/// Snapshot refresh interval.
pub const REFRESH_MS: u64 = 100;
/// Minimum time between two STARTs of one side.
pub const START_INTERVAL_MS: u64 = 500;
/// Minimum time between two tab / scroll presses of one side.
pub const PRESS_INTERVAL_MS: u64 = 150;
/// Minimum time between two pinpad keys of one side.
pub const PINPAD_INTERVAL_MS: u64 = 300;
/// How often a missing result root layer is looked for again.
const LAYER_RETRY_MS: u64 = 500;
/// Children that identify the result root layer.
const ROOT_CHILDREN: [&str; 4] = ["tab_1p_usr", "tab_2p_usr", "eamu_1p_usr", "eamu_2p_usr"];
/// The GraphTab's own rect is used when at least this big.
const MIN_BODY: f64 = 40.0;

/// The versus CONTINUE widget.
pub const CONTINUE_ID: WidgetId = 1;
const CONTINUE_W: f32 = 260.0;
const CONTINUE_H: f32 = 58.0;
const CONTINUE_MARGIN: f32 = 22.0;

const TAB_SHAPES: ShapeSet = ShapeSet {
    drag: false,
    long_press: false,
    swipe: true,
    double_tap: false,
    two_finger_tap: false,
};

#[derive(Default)]
pub struct Results {
    phase: Option<Phase>,
    targets: [Option<SideTargets>; 2],
    refreshed_ms: Option<u64>,
    layer: Option<u32>,
    layer_tried_ms: Option<u64>,
    last_start_ms: [Option<u64>; 2],
    last_press_ms: [Option<u64>; 2],
    last_pinpad_ms: [Option<u64>; 2],
    /// The contact pressing a target, and the target's rect.
    pressed: Option<(u32, logic::Rect)>,
    logged_unknown: bool,
}

impl Results {
    pub fn new() -> Self {
        Self::default()
    }

    fn phase(&self) -> Phase {
        self.phase.unwrap_or(Phase::Unknown)
    }

    fn refresh(&mut self, now: u64, force: bool) {
        let due = self
            .refreshed_ms
            .is_none_or(|t| now.saturating_sub(t) >= REFRESH_MS);
        if !force && !due {
            return;
        }
        self.refreshed_ms = Some(now);
        let screen = ui_tree::result_screen();
        let phase = logic::phase_of(screen.map(|s| (s.state, s.tab_state)));
        if phase == Phase::Unknown && !self.logged_unknown {
            self.logged_unknown = true;
            if touch_input::log_input() {
                log_info!(
                    "TouchControls: results phase unknown (derived={}) -- v1 behaviour",
                    ui_tree::result_available()
                );
            }
        }
        if self.phase != Some(phase) && touch_input::log_input() {
            log_info!("TouchControls: results phase -> {:?}", phase);
        }
        self.phase = Some(phase);
        self.targets = [None, None];
        if let (Phase::Tabs, Some(screen)) = (phase, screen) {
            let layer = self.root_layer(now);
            for side in 0..2 {
                if let Some(t) = self.targets.get_mut(side) {
                    *t = side_targets(&screen, side, layer);
                }
            }
        }
    }

    /// The result root layer (cached, re-validated).
    fn root_layer(&mut self, now: u64) -> Option<u32> {
        if let Some(id) = self.layer {
            if bm2d_api::layer_has_children(id, &ROOT_CHILDREN) {
                return Some(id);
            }
            self.layer = None;
        }
        if self
            .layer_tried_ms
            .is_some_and(|t| now.saturating_sub(t) < LAYER_RETRY_MS)
        {
            return None;
        }
        self.layer_tried_ms = Some(now);
        self.layer = bm2d_api::find_layer_by_children(&ROOT_CHILDREN);
        self.layer
    }

    fn act(&mut self, action: Action, ctx: &FrameContext, out: &mut ActuationQueue) {
        let now = ctx.now_ms;
        match action {
            Action::Start(side) => {
                let Some(last) = self.last_start_ms.get_mut(side) else {
                    return;
                };
                let recent = last.is_some_and(|t| now.saturating_sub(t) < START_INTERVAL_MS);
                if recent || !input_manager::menu_requests_idle(side) {
                    trace("START dropped (still in flight)", side);
                    return;
                }
                if out.push(ActuationCmd::MenuPulse {
                    side,
                    button: MenuButton::Start,
                }) {
                    *last = Some(now);
                }
            }
            Action::TabJump { side, index } => {
                if out.push(ActuationCmd::ResultTab { side, index }) {
                    trace("tab jump", side);
                }
            }
            Action::Press { side, dir } => {
                let Some(last) = self.last_press_ms.get_mut(side) else {
                    return;
                };
                if last.is_some_and(|t| now.saturating_sub(t) < PRESS_INTERVAL_MS) {
                    return;
                }
                let button = match dir {
                    Dir::Up => MenuButton::Up,
                    Dir::Down => MenuButton::Down,
                    Dir::Left => MenuButton::Left,
                    Dir::Right => MenuButton::Right,
                };
                if out.push(ActuationCmd::MenuPulse { side, button }) {
                    *last = Some(now);
                }
            }
            Action::Pinpad { side, key } => {
                let Some(last) = self.last_pinpad_ms.get_mut(side) else {
                    return;
                };
                if last.is_some_and(|t| now.saturating_sub(t) < PINPAD_INTERVAL_MS) {
                    return;
                }
                if out.push(ActuationCmd::PinpadPulse { side, key }) {
                    *last = Some(now);
                }
            }
            Action::Ignore(why) => {
                if touch_input::log_input() {
                    log_info!("TouchControls: results tap ignored ({:?})", why);
                }
            }
        }
    }

    /// The target rect under `(x, y)` for the attributed side (tab phase).
    fn target_rect(&self, side: Option<usize>, x: f32, y: f32) -> Option<logic::Rect> {
        let t = self.targets.get(side?)?.as_ref()?;
        t.headers
            .iter()
            .map(|(_, r)| *r)
            .chain(t.left_arrow)
            .chain(t.right_arrow)
            .chain(t.eamu)
            .find(|r| logic::inside(*r, x, y))
    }
}

fn trace(what: &str, side: usize) {
    if touch_input::log_input() {
        log_info!("TouchControls: results {} (P{})", what, side + 1);
    }
}

fn to_rect(r: UiRect) -> Option<logic::Rect> {
    let ok = r.is_finite() && r.width() > 0.0 && r.height() > 0.0;
    ok.then(|| (r.x0 as f32, r.y0 as f32, r.x1 as f32, r.y1 as f32))
}

/// A clip's drawn rect, falling back to its box (placeholder clips the game
/// draws sprites over).
fn clip_target(layer: u32, path: &str) -> Option<logic::Rect> {
    ui_tree::clip_draw_rect(layer, path)
        .and_then(to_rect)
        .or_else(|| ui_tree::clip_box(layer, path).and_then(to_rect))
}

fn side_targets(screen: &ResultScreen, side: usize, layer: Option<u32>) -> Option<SideTargets> {
    let actor = screen.actors.get(side).copied().flatten()?;
    let tabs = ui_tree::result_tabs(actor)?;
    let raw: Vec<(usize, logic::Rect, bool)> = tabs
        .headers
        .iter()
        .filter(|h| h.class == UiClass::TabHeader)
        .filter_map(|h| to_rect(h.rect).map(|r| (h.index, r, h.visible)))
        .collect();
    let headers = logic::visible_headers(&raw, tabs.strip.and_then(to_rect));
    let n = side + 1;
    let mut t = SideTargets {
        headers,
        current: tabs.index,
        ..SideTargets::default()
    };
    if let Some(layer) = layer {
        t.left_arrow = clip_target(layer, &format!("tab_{n}p_usr/button_l_usr"));
        t.right_arrow = clip_target(layer, &format!("tab_{n}p_usr/button_r_usr"));
        let eamu = format!("eamu_{n}p_usr");
        if ui_tree::clip_visible(layer, &eamu) == Some(true) {
            t.eamu = ui_tree::clip_draw_rect(layer, &eamu).and_then(to_rect);
        }
    }
    if let Some((UiClass::GraphTab, own)) = tabs.current {
        t.graph = own
            .filter(|r| r.width() >= MIN_BODY && r.height() >= MIN_BODY)
            .and_then(to_rect)
            .or_else(|| {
                // The tab content follows the bar's `dummy_tab_usr` clip inside
                // `tab_frame_usr` (WindowActor's update); `window_%dp_usr`
                // last.
                let l = layer?;
                [
                    format!("tab_{n}p_usr/tab_frame_usr"),
                    format!("tab_{n}p_usr/dummy_tab_usr"),
                ]
                .iter()
                .filter_map(|p| clip_target(l, p))
                .find(|r| f64::from(r.2 - r.0) >= MIN_BODY && f64::from(r.3 - r.1) >= MIN_BODY)
                .or_else(|| {
                    ui_tree::clip_draw_rect(l, &format!("window_{n}p_usr")).and_then(to_rect)
                })
            });
    }
    Some(t)
}

fn first_human(ctx: &FrameContext) -> Option<usize> {
    (0..2).find(|&s| ctx.sides.is_human(s))
}

fn dir_of(d: touch_input::gesture::Direction) -> Dir {
    use touch_input::gesture::Direction as D;
    match d {
        D::Left => Dir::Left,
        D::Right => Dir::Right,
        D::Up => Dir::Up,
        D::Down => Dir::Down,
    }
}

impl Controller for Results {
    fn name(&self) -> &'static str {
        "results"
    }

    fn accepts(&self, scene: i32, ctx: &FrameContext) -> bool {
        super::super::gates::results_accepts(scene, ctx.sides)
    }

    fn on_event(&mut self, ev: &TouchEvent, ctx: &mut FrameContext, out: &mut ActuationQueue) {
        let versus = ctx.sides.is_versus();
        match *ev {
            TouchEvent::Down { contact, at, .. } => {
                self.refresh(ctx.now_ms, true);
                self.pressed = if self.phase() == Phase::Tabs {
                    let side = attribution::attribute(ctx.sides, None, at.x);
                    self.target_rect(side, at.x, at.y).map(|r| (contact, r))
                } else {
                    None
                };
            }
            TouchEvent::Tap { contact, at } => {
                self.clear_press(contact);
                self.refresh(ctx.now_ms, true);
                let side = attribution::attribute(ctx.sides, None, at.x);
                let action = logic::plan_tap(self.phase(), versus, side, &self.targets, at.x, at.y);
                if touch_input::log_input() && matches!(action, Action::Start(_)) {
                    self.log_tab_debug(side);
                }
                self.act(action, ctx, out);
            }
            TouchEvent::Swipe {
                contact,
                start,
                dir,
            } => {
                self.clear_press(contact);
                let side = attribution::swipe_side(ctx.sides, start.x);
                let action = logic::plan_swipe(self.phase(), side, dir_of(dir));
                self.act(action, ctx, out);
            }
            TouchEvent::Cancel { contact, .. } | TouchEvent::DragEnd { contact, .. } => {
                self.clear_press(contact)
            }
            _ => {}
        }
    }

    fn tick(&mut self, now_ms: u64, _ctx: &mut FrameContext, _out: &mut ActuationQueue) {
        self.refresh(now_ms, false);
    }

    fn shapes(&self) -> ShapeSet {
        if self.phase() == Phase::Tabs {
            TAB_SHAPES
        } else {
            ShapeSet::TAP_ONLY
        }
    }

    fn widgets(&self, ctx: &FrameContext, out: &mut WidgetList) {
        if logic::continue_shown(self.phase(), ctx.sides.is_versus()) {
            let rect = wl::bottom_centre(CONTINUE_W, CONTINUE_H, CONTINUE_MARGIN);
            out.push(WidgetSpec::new(
                CONTINUE_ID,
                rect,
                Body::Primary,
                Label::Continue,
            ));
        }
    }

    fn on_widget(&mut self, id: WidgetId, ctx: &mut FrameContext, out: &mut ActuationQueue) {
        if id != CONTINUE_ID || !logic::continue_shown(self.phase(), ctx.sides.is_versus()) {
            return;
        }
        if let Some(side) = first_human(ctx) {
            trace("CONTINUE", side);
            self.act(Action::Start(side), ctx, out);
        }
    }

    fn highlight(&self) -> Option<(f32, f32, f32, f32)> {
        self.pressed.map(|(_, r)| r)
    }

    fn reset(&mut self) {
        *self = Self {
            layer: self.layer,
            ..Self::default()
        };
    }
}

impl Results {
    /// Diagnostic (`log_input`): what the current tab of `side` resolved to
    /// when a tab-phase tap fell through to START.
    fn log_tab_debug(&self, side: Option<usize>) {
        let Some(side) = side.filter(|_| self.phase() == Phase::Tabs) else {
            return;
        };
        let current = ui_tree::result_screen()
            .and_then(|s| s.actors.get(side).copied().flatten())
            .and_then(ui_tree::result_tabs)
            .map(|t| {
                (
                    t.index,
                    t.current
                        .map(|(c, r)| (c, r.map(|r| (r.x0, r.y0, r.x1, r.y1)))),
                )
            });
        let graph = self
            .targets
            .get(side)
            .and_then(|t| t.as_ref())
            .and_then(|t| t.graph);
        log_info!(
            "TouchControls: results P{} START: current tab {:?}, graph target {:?}",
            side + 1,
            current,
            graph
        );
    }

    fn clear_press(&mut self, contact: u32) {
        if self.pressed.is_some_and(|(c, _)| c == contact) {
            self.pressed = None;
        }
    }
}
