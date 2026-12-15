//! The payment windows of mode select, scene 20 (design R67 / R81, §4.8
//! payment.rs; sweep G-P2-1) — the decisions are in
//! [`super::payment_logic`] and [`super::select_taps`]. Mode select hands
//! every event, its widgets and its highlight here while a payment window
//! of either side is open ([`Payment::claims`]).
//!
//! Reads (game thread, at most every 100 ms while delegated and at every
//! Down / Tap — mode select's forced [`Payment::claims`], so a tap sees the
//! live cursor): `ui_tree::payment_windows` (side, phase, cursor,
//! selectable items, layer) and the window layer's `itemNN_usr/base_usr`
//! (else `itemNN_usr`) and `return_usr` drawn rects.
//!
//! - Tap a selectable item = the cursor jumps there (`PaymentCursor`: the
//!   game's own step, so unaffordable items stay skipped; walk fallback
//!   `MenuSteps` when the step routine's cross-check missed). Tap the item
//!   the cursor is on = START (buy), R81: only when the live cursor already
//!   sits on it as the tap arrives and its focus settled
//!   (`focus::MONEY_SETTLE_MS`) — never a START queued behind a pending
//!   focus — so a too-fast double tap only focuses. No CONFIRM widget.
//! - "Return": tap = focus, tap again (or double-tap) = START (no money).
//! - An unaffordable item: nothing.
//! - Receipt (PASELI result): an own-half tap = START for that side.
//!
//! STARTs are at most one per side every 500 ms and only while that side
//! has no menu press in flight. Bot sides never act. Traces carry no
//! coordinates. Degradation: derivations missing → no window is ever
//! seen and mode select keeps ignoring touch once a side decided.

use crate::log_info;
use crate::services::input_manager;
use crate::services::touch_input::{self, TouchEvent};
use crate::services::ui_tree::{self, PaymentWindow, Rect as UiRect};

use super::super::actuation::{
    ActuationCmd, ActuationQueue, AfterCond, CmdState, MenuButton, Outcome,
};
use super::payment_logic::{self as logic, Item, ItemKind, Phase};
use super::select_taps::{Dep, Plan, Rect, SelectTaps, TapInfo};
use super::FrameContext;

/// Minimum time between two STARTs of one side.
const START_INTERVAL_MS: u64 = 500;
/// How often the windows are re-read between events.
const REFRESH_MS: u64 = 100;

/// One window as a tap sees it.
struct View {
    win: PaymentWindow,
    phase: Phase,
    targets: Vec<(Item, Rect)>,
}

#[derive(Default)]
pub struct Payment {
    taps: [SelectTaps<Item>; 2],
    views: Vec<View>,
    refreshed_ms: Option<u64>,
    down: Option<(u32, u64)>,
    pressed: Option<(u32, Rect)>,
    last_start_ms: [Option<u64>; 2],
}

fn to_rect(r: UiRect) -> Option<Rect> {
    let ok = r.is_finite() && r.width() > 0.0 && r.height() > 0.0 && r.on_canvas();
    ok.then(|| (r.x0 as f32, r.y0 as f32, r.x1 as f32, r.y1 as f32))
}

fn trace(what: &str) {
    if touch_input::log_input() {
        log_info!("TouchControls: payment {}", what);
    }
}

fn dep_of(out: &ActuationQueue) -> impl Fn(u32) -> Dep + '_ {
    |id| match out.state(id) {
        CmdState::Queued => Dep::Queued,
        CmdState::Ran(o) => Dep::Ran {
            ok: o != Outcome::Dropped,
        },
        CmdState::Unknown => Dep::Unknown,
    }
}

fn phase_of(w: &PaymentWindow) -> Phase {
    if !w.open {
        Phase::Closed
    } else if w.select {
        Phase::Select
    } else if w.receipt {
        Phase::Receipt
    } else {
        Phase::Busy
    }
}

fn targets_of(w: &PaymentWindow) -> Vec<(Item, Rect)> {
    let Some(layer) = w.layer.filter(|_| w.open) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for i in 0..w.selectable.len().min(logic::ITEM_SLOTS) {
        let rect = logic::ITEM_BASE_CLIPS
            .get(i)
            .and_then(|c| ui_tree::clip_draw_rect(layer, c))
            .or_else(|| {
                logic::ITEM_CLIPS
                    .get(i)
                    .and_then(|c| ui_tree::clip_draw_rect(layer, c))
            })
            .and_then(to_rect);
        if let Some(r) = rect {
            out.push((Item::Slot(i), r));
        }
    }
    if let Some(r) = ui_tree::clip_draw_rect(layer, logic::RETURN_CLIP).and_then(to_rect) {
        out.push((Item::Return, r));
    }
    out
}

impl Payment {
    pub fn new() -> Self {
        Self::default()
    }

    fn refresh(&mut self, now: u64) {
        self.refreshed_ms = Some(now);
        self.views = ui_tree::payment_windows()
            .into_iter()
            .map(|win| View {
                phase: phase_of(&win),
                targets: targets_of(&win),
                win,
            })
            .collect();
    }

    fn view(&self, side: usize) -> Option<&View> {
        self.views.iter().find(|v| v.win.side == side)
    }

    /// Re-read the windows (at most every [`REFRESH_MS`] unless `force`);
    /// whether one is open (mode select then hands everything here).
    pub fn claims(&mut self, now: u64, force: bool) -> bool {
        let due = self
            .refreshed_ms
            .is_none_or(|t| now.saturating_sub(t) >= REFRESH_MS);
        if force || due {
            self.refresh(now);
        }
        self.views.iter().any(|v| v.phase != Phase::Closed)
    }

    /// START for `side` under the limiter (one per 500 ms, none while a
    /// press is in flight); `behind` = a focus to wait for.
    fn start(
        &mut self,
        side: usize,
        behind: Option<u32>,
        now: u64,
        out: &mut ActuationQueue,
    ) -> bool {
        let Some(last) = self.last_start_ms.get_mut(side) else {
            return false;
        };
        if last.is_some_and(|t| now.saturating_sub(t) < START_INTERVAL_MS) {
            trace("START dropped (too soon)");
            return false;
        }
        if !input_manager::menu_requests_idle(side) {
            trace("START dropped (a press is still in flight)");
            return false;
        }
        let start = ActuationCmd::MenuPulse {
            side,
            button: MenuButton::Start,
        };
        let cmd = match behind {
            Some(id) => ActuationCmd::After {
                id,
                when: AfterCond::Landed,
                then: Box::new(start),
            },
            None => start,
        };
        if !out.push(cmd) {
            return false;
        }
        *last = Some(now);
        if touch_input::log_input() {
            log_info!("TouchControls: payment START (P{})", side + 1);
        }
        true
    }

    /// Focus `item` of `side`'s window: the instant jump, else a walk.
    fn focus(&mut self, side: usize, item: Item, now: u64, out: &mut ActuationQueue) {
        let Some(v) = self.view(side) else {
            return;
        };
        let window = v.win.actor;
        let target = item.cursor();
        let id = if ui_tree::payment_jump_available() {
            out.push_tracked(ActuationCmd::PaymentCursor { window, target })
        } else {
            match logic::plan_cursor(v.win.cursor, target, &v.win.selectable) {
                Some(p) if p.count > 0 && input_manager::menu_requests_idle(side) => out
                    .push_tracked(ActuationCmd::MenuSteps {
                        side,
                        button: if p.up {
                            MenuButton::Up
                        } else {
                            MenuButton::Down
                        },
                        count: p.count,
                    }),
                _ => None,
            }
        };
        if let Some(t) = self.taps.get_mut(side) {
            t.focused(item, id, now);
        }
        if touch_input::log_input() {
            log_info!(
                "TouchControls: payment P{} focus {:?} ({})",
                side + 1,
                item,
                if id.is_some() { "queued" } else { "refused" }
            );
        }
    }

    fn on_tap(
        &mut self,
        contact: u32,
        x: f32,
        y: f32,
        ctx: &FrameContext,
        out: &mut ActuationQueue,
    ) {
        let down_ms = match self.down {
            Some((c, t)) if c == contact => t,
            _ => ctx.now_ms,
        };
        let mut phases = [Phase::Closed; 2];
        for v in &self.views {
            if let Some(p) = phases.get_mut(v.win.side) {
                *p = v.phase;
            }
        }
        if let Some(side) = logic::receipt_side(x, phases, ctx.sides.bot) {
            self.start(side, None, ctx.now_ms, out);
            return;
        }
        let hit = self
            .views
            .iter()
            .filter(|v| v.phase == Phase::Select && ctx.sides.bot.get(v.win.side) == Some(&false))
            .find_map(|v| {
                logic::hit(&v.targets, x, y).map(|(item, _)| {
                    (
                        v.win.side,
                        item,
                        logic::is_current(item, v.win.cursor),
                        logic::classify(item, &v.win.selectable),
                    )
                })
            });
        let Some((side, item, is_current, kind)) = hit else {
            trace("tap ignored (no item)");
            return;
        };
        // A START (or a walk) of this side still in flight: moving the
        // cursor now could retarget it.
        if !input_manager::menu_requests_idle(side) {
            trace("tap ignored (a press is still in flight)");
            return;
        }
        let tap = TapInfo {
            down_ms,
            now_ms: ctx.now_ms,
            side: Some(side),
        };
        let money = match kind {
            Some(ItemKind::Money) => true,
            Some(ItemKind::Return) => false,
            Some(ItemKind::Unaffordable) | None => {
                trace("tap ignored (unaffordable)");
                return;
            }
        };
        let Some(taps) = self.taps.get_mut(side) else {
            return;
        };
        match taps.plan_money(Some((item, is_current)), money, tap, dep_of(out)) {
            Plan::Ignore(why) => {
                if touch_input::log_input() {
                    log_info!("TouchControls: payment tap ignored ({:?})", why);
                }
            }
            Plan::Focus(item) => self.focus(side, item, ctx.now_ms, out),
            // A money commit never runs behind a focus (`plan_money`).
            Plan::Commit { side, behind, .. } => {
                self.start(side, behind, ctx.now_ms, out);
            }
        }
    }

    fn press_rect(&self, x: f32, y: f32) -> Option<Rect> {
        self.views
            .iter()
            .filter(|v| v.phase == Phase::Select)
            .find_map(|v| {
                logic::hit(&v.targets, x, y)
                    .filter(|(item, _)| {
                        logic::classify(*item, &v.win.selectable) != Some(ItemKind::Unaffordable)
                    })
                    .map(|(_, r)| r)
            })
    }

    fn clear_press(&mut self, contact: u32) {
        if self.pressed.is_some_and(|(c, _)| c == contact) {
            self.pressed = None;
        }
    }

    pub fn on_event(&mut self, ev: &TouchEvent, ctx: &FrameContext, out: &mut ActuationQueue) {
        match *ev {
            TouchEvent::Down { contact, at, .. } => {
                self.down = Some((contact, ctx.now_ms));
                self.pressed = self.press_rect(at.x, at.y).map(|r| (contact, r));
            }
            TouchEvent::Tap { contact, at } => {
                self.clear_press(contact);
                self.on_tap(contact, at.x, at.y, ctx, out);
            }
            TouchEvent::Cancel { contact }
            | TouchEvent::DragStart { contact, .. }
            | TouchEvent::DragEnd { contact, .. }
            | TouchEvent::LongPress { contact, .. } => self.clear_press(contact),
            _ => {}
        }
    }

    pub fn highlight(&self) -> Option<(f32, f32, f32, f32)> {
        self.pressed.map(|(_, r)| r)
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }
}
