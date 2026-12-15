//! Mode select, scene 20 (design R55, §4.7 mode_select.rs) — the decisions
//! are in [`super::mode_select_logic`] and [`super::select_taps`].
//!
//! Reads (game thread, at every Down / Tap): the live `SelectStyleSequence`
//! (`ui_tree::mode_screen`: its input state, the begun sides and the panel
//! tree — the root GridPanel, its two row grids and their StylePanels) and
//! the mode root layer's page-switch hint clips (found by its children,
//! no offset).
//!
//! Acts only in the sequence's input state. Once a side decided, its
//! payment window opens (sequence state 2): while any payment window is
//! open every event, the widgets and the highlight go to
//! [`super::payment::Payment`] (R67). Tap a visible panel = focus it (`GridSelect` in its row; a
//! panel of the other page selects the row in the root grid first — the
//! game's own paged-list order — then the panel; the panel's own select
//! callback sets the mode and plays its voice). Tap the focused panel (or
//! double-tap) = START for the side `mode_select_logic::decide_side` picks
//! under the game's decide rules, queued behind a selection in flight, at
//! most one per side every 500 ms and only while that side has no menu
//! press in flight. A tap on the shown "change" hint switches the page
//! (the battle page only while its row is enabled, i.e. pairing allows it).
//!
//! Degradation: derivations missing → `mode_screen()` is `None` and touch
//! does nothing here (v1). Traces carry no coordinates.

use crate::log_info;
use crate::services::touch_input::{self, TouchEvent};
use crate::services::ui_tree::{self, ModeScreen, Rect as UiRect};
use crate::services::{bm2d_api, input_manager};

use super::super::actuation::{
    ActuationCmd, ActuationQueue, AfterCond, CmdId, CmdState, GridTarget, MenuButton, Outcome,
};
use super::super::gates;
use super::mode_select_logic::{self as logic, ChangeClip, FocusSteps, ModeItem, PanelTarget};
use super::payment::Payment;
use super::select_taps::{inside, Dep, Plan, Rect, SelectTaps, TapInfo};
use super::{Controller, FrameContext};

/// How often a missing layer is looked for again.
const LAYER_RETRY_MS: u64 = 500;

/// What a tap sees.
struct Snap {
    screen: ModeScreen,
    targets: Vec<PanelTarget>,
    /// Shown hint clips and their rects.
    changes: Vec<(ChangeClip, Rect)>,
}

#[derive(Default)]
pub struct ModeSelect {
    taps: SelectTaps<ModeItem>,
    down: Option<(u32, u64)>,
    pressed: Option<(u32, Rect)>,
    layer: Option<u32>,
    layer_tried_ms: Option<u64>,
    logged_unavailable: bool,
    payment: Payment,
    /// A payment window was open at the last check.
    paying: bool,
}

fn dep_of(out: &ActuationQueue) -> impl Fn(u32) -> Dep + '_ {
    |id: CmdId| match out.state(id) {
        CmdState::Queued => Dep::Queued,
        CmdState::Ran(o) => Dep::Ran {
            ok: o != Outcome::Dropped,
        },
        CmdState::Unknown => Dep::Unknown,
    }
}

fn to_rect(r: UiRect) -> Option<Rect> {
    let ok = r.is_finite() && r.width() > 0.0 && r.height() > 0.0 && r.on_canvas();
    ok.then(|| (r.x0 as f32, r.y0 as f32, r.x1 as f32, r.y1 as f32))
}

fn trace(what: &str) {
    if touch_input::log_input() {
        log_info!("TouchControls: mode select {}", what);
    }
}

impl ModeSelect {
    pub fn new() -> Self {
        Self::default()
    }

    /// The mode root layer (cached, re-validated).
    fn root_layer(&mut self, now: u64) -> Option<u32> {
        if let Some(id) = self.layer {
            if bm2d_api::layer_has_children(id, &logic::ROOT_CHILDREN) {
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
        self.layer = bm2d_api::find_layer_by_children(&logic::ROOT_CHILDREN);
        self.layer
    }

    fn snapshot(&mut self, now: u64) -> Option<Snap> {
        let Some(screen) = ui_tree::mode_screen() else {
            if !self.logged_unavailable {
                self.logged_unavailable = true;
                trace(if ui_tree::mode_select_available() {
                    "screen not read -- touch inactive"
                } else {
                    "derivations missing -- touch inactive"
                });
            }
            return None;
        };
        let mut targets = Vec::new();
        for (row, r) in screen.rows.iter().enumerate() {
            for p in r.panels.iter().filter(|p| p.visible) {
                if let Some(rect) = to_rect(p.rect) {
                    targets.push(PanelTarget {
                        item: ModeItem {
                            row,
                            index: p.index,
                        },
                        rect,
                    });
                }
            }
        }
        let mut changes = Vec::new();
        if let Some(layer) = self.root_layer(now) {
            for (clip, name) in [
                (ChangeClip::ToBattle, logic::CHANGE_TO_BATTLE_CLIP),
                (ChangeClip::ToNormal, logic::CHANGE_TO_NORMAL_CLIP),
            ] {
                if ui_tree::clip_visible(layer, name) != Some(true) {
                    continue;
                }
                if let Some(r) = ui_tree::clip_draw_rect(layer, name).and_then(to_rect) {
                    changes.push((clip, r));
                }
            }
        }
        Some(Snap {
            screen,
            targets,
            changes,
        })
    }

    fn focus(&mut self, snap: &Snap, item: ModeItem, now: u64, out: &mut ActuationQueue) {
        let screen = &snap.screen;
        let (Some(row), Some(root_cur)) = (screen.rows.get(item.row), screen.root_cur) else {
            self.taps.focused(item, None, now);
            return;
        };
        let Some(panel) = row.panels.iter().find(|p| p.index == item.index) else {
            self.taps.focused(item, None, now);
            return;
        };
        let select_panel = ActuationCmd::GridSelect {
            target: GridTarget {
                grid: row.grid,
                index: item.index,
                child: panel.node,
            },
        };
        let id = match logic::focus_steps(item, root_cur) {
            FocusSteps::InRow => out.push_tracked(select_panel),
            FocusSteps::RowThenPanel => out
                .push_tracked(ActuationCmd::GridSelect {
                    target: GridTarget {
                        grid: screen.root,
                        index: item.row,
                        child: row.grid,
                    },
                })
                .and_then(|id| {
                    out.push_tracked(ActuationCmd::After {
                        id,
                        when: AfterCond::Landed,
                        then: Box::new(select_panel),
                    })
                }),
        };
        self.taps.focused(item, id, now);
        if touch_input::log_input() {
            log_info!(
                "TouchControls: mode select focus row {} panel {} ({:?})",
                item.row,
                item.index,
                id.is_some()
            );
        }
    }

    fn switch_page(&mut self, snap: &Snap, clip: ChangeClip, out: &mut ActuationQueue) {
        let screen = &snap.screen;
        let battle_enabled = screen
            .rows
            .get(logic::BATTLE_ROW)
            .is_some_and(|r| r.enabled);
        let Some(target) = screen
            .root_cur
            .and_then(|cur| logic::page_target(clip, cur, screen.rows.len(), battle_enabled))
        else {
            trace("page switch ignored");
            return;
        };
        let Some(row) = screen.rows.get(target) else {
            return;
        };
        self.taps.forget();
        if out.push(ActuationCmd::GridSelect {
            target: GridTarget {
                grid: screen.root,
                index: target,
                child: row.grid,
            },
        }) && touch_input::log_input()
        {
            log_info!("TouchControls: mode select page -> row {}", target);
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
        let Some(snap) = self.snapshot(ctx.now_ms) else {
            return;
        };
        if !snap.screen.input {
            trace("tap ignored (payment open / not taking input)");
            return;
        }
        let hit = logic::hit(&snap.targets, x, y);
        if hit.is_none() {
            if let Some((clip, _)) = snap.changes.iter().find(|(_, r)| inside(*r, x, y)) {
                let clip = *clip;
                self.switch_page(&snap, clip, out);
                return;
            }
        }
        let root_cur = snap.screen.root_cur.unwrap_or(usize::MAX);
        let hit = hit.map(|t| {
            let row_cur = snap.screen.rows.get(t.item.row).and_then(|r| r.cur);
            (t.item, logic::is_current(t.item, root_cur, row_cur))
        });
        let side = logic::decide_side(snap.screen.started, ctx.sides.bot, logic::touch_half(x));
        let tap = TapInfo {
            down_ms,
            now_ms: ctx.now_ms,
            side,
        };
        match self.taps.plan(hit, tap, dep_of(out)) {
            Plan::Ignore(why) => {
                if touch_input::log_input() {
                    log_info!("TouchControls: mode select tap ignored ({:?})", why);
                }
            }
            Plan::Focus(item) => self.focus(&snap, item, ctx.now_ms, out),
            Plan::Commit { side, behind, .. } => {
                if !input_manager::menu_requests_idle(side) {
                    trace("START dropped (a press is still in flight)");
                    return;
                }
                let start = ActuationCmd::MenuPulse {
                    side,
                    button: MenuButton::Start,
                };
                let cmd = match behind {
                    Some(id) => ActuationCmd::After {
                        id,
                        when: AfterCond::Succeeded,
                        then: Box::new(start),
                    },
                    None => start,
                };
                if out.push(cmd) && touch_input::log_input() {
                    log_info!("TouchControls: mode select START (P{})", side + 1);
                }
            }
        }
    }

    fn press_rect(&mut self, now: u64, x: f32, y: f32) -> Option<Rect> {
        let snap = self.snapshot(now)?;
        if !snap.screen.input {
            return None;
        }
        logic::hit(&snap.targets, x, y).map(|t| t.rect).or_else(|| {
            snap.changes
                .iter()
                .find(|(_, r)| inside(*r, x, y))
                .map(|(_, r)| *r)
        })
    }

    fn clear_press(&mut self, contact: u32) {
        if self.pressed.is_some_and(|(c, _)| c == contact) {
            self.pressed = None;
        }
    }
}

impl Controller for ModeSelect {
    fn name(&self) -> &'static str {
        "mode_select"
    }

    fn accepts(&self, scene: i32, _ctx: &FrameContext) -> bool {
        gates::mode_select_accepts(scene)
    }

    fn tick(&mut self, now_ms: u64, _ctx: &mut FrameContext, _out: &mut ActuationQueue) {
        let paying = self.payment.claims(now_ms, false);
        if !paying && self.paying {
            self.payment.reset();
        }
        if paying != self.paying {
            self.paying = paying;
            self.pressed = None;
            trace(if paying {
                "-> payment window open"
            } else {
                "<- payment windows closed"
            });
        }
    }

    fn on_event(&mut self, ev: &TouchEvent, ctx: &mut FrameContext, out: &mut ActuationQueue) {
        if matches!(ev, TouchEvent::Down { .. } | TouchEvent::Tap { .. }) {
            self.paying = self.payment.claims(ctx.now_ms, true);
        }
        if self.paying {
            self.payment.on_event(ev, ctx, out);
            return;
        }
        match *ev {
            TouchEvent::Down { contact, at, .. } => {
                self.down = Some((contact, ctx.now_ms));
                self.pressed = self
                    .press_rect(ctx.now_ms, at.x, at.y)
                    .map(|r| (contact, r));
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

    fn highlight(&self) -> Option<(f32, f32, f32, f32)> {
        if self.paying {
            return self.payment.highlight();
        }
        self.pressed.map(|(_, r)| r)
    }

    fn reset(&mut self) {
        self.payment.reset();
        *self = Self {
            layer: self.layer,
            logged_unavailable: self.logged_unavailable,
            payment: std::mem::take(&mut self.payment),
            ..Self::default()
        };
    }
}
