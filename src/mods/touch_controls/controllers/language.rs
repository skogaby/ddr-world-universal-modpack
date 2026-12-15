//! Language select, scene 42 (design R56, A6, §4.7 language.rs) — the
//! decisions are in [`super::language_logic`] and [`super::select_taps`].
//!
//! Reads (game thread, at every Down / Tap): the `LanguageWindowActor`
//! under the live `PreEntrySequence` (`ui_tree::language_window`: choosing
//! state, selection, language count — derived per build) and its movie
//! layer's clips (found by its children `lang1_usr` … `lang3_usr`, no
//! offset): each shown language's drawn rect.
//!
//! Acts only while the window is choosing: tap a language = select it at
//! once (`ActuationCmd::LanguageStep`: the game's own `lang_select_switch`
//! |Δ| times in one frame, each step relighting its clips and playing its
//! voice — A6); tap the selected language, or tap a language again within
//! the commit window (a double tap) = START for the attributed side (the
//! screen is cabinet-wide; either pad decides). START is queued behind a
//! selection still in flight, at most one per side every 500 ms, and only
//! while that side has no menu press in flight.
//!
//! Degradation: when the window derivations missed, the selection is read
//! from the selected language's effect clip (`langN_usr/ef`) and the count
//! from the item clips' visibility, and a tap walks there with paced LEFT /
//! RIGHT presses (`MenuSteps`; a START tap is refused until the walk is done). No layer
//! / no actor → touch does nothing here (v1).

use crate::log_info;
use crate::services::touch_input::{self, TouchEvent};
use crate::services::ui_tree::{self, Rect as UiRect};
use crate::services::{bm2d_api, input_manager};

use super::super::actuation::{
    ActuationCmd, ActuationQueue, AfterCond, CmdId, CmdState, MenuButton, Outcome,
};
use super::super::{attribution, gates};
use super::language_logic::{self as logic, Step, EFFECT_CLIPS, ITEM_CLIPS, MAX_LANGS};
use super::select_taps::{Dep, Plan, Rect, SelectTaps, TapInfo};
use super::{Controller, FrameContext};

/// How often a missing layer is looked for again.
const LAYER_RETRY_MS: u64 = 500;

/// What a tap sees.
#[derive(Clone, Copy, Debug, Default)]
struct Snap {
    choosing: bool,
    sel: Option<usize>,
    count: usize,
    rects: [Option<Rect>; MAX_LANGS],
    /// The derived window (instant jumps) vs the clip fallback (walks).
    instant: bool,
}

#[derive(Default)]
pub struct Language {
    taps: SelectTaps<usize>,
    /// The contact down now and when it came down.
    down: Option<(u32, u64)>,
    /// The contact pressing a language, and its rect.
    pressed: Option<(u32, Rect)>,
    layer: Option<u32>,
    layer_tried_ms: Option<u64>,
    logged_fallback: bool,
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
    let ok = r.is_finite() && r.width() > 0.0 && r.height() > 0.0;
    ok.then(|| (r.x0 as f32, r.y0 as f32, r.x1 as f32, r.y1 as f32))
}

fn trace(what: &str) {
    if touch_input::log_input() {
        log_info!("TouchControls: language {}", what);
    }
}

impl Language {
    pub fn new() -> Self {
        Self::default()
    }

    /// The language movie layer (cached, re-validated).
    fn root_layer(&mut self, now: u64) -> Option<u32> {
        if let Some(id) = self.layer {
            if bm2d_api::layer_has_children(id, &ITEM_CLIPS) {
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
        self.layer = bm2d_api::find_layer_by_children(&ITEM_CLIPS);
        self.layer
    }

    fn snapshot(&mut self, now: u64) -> Option<Snap> {
        let layer = self.root_layer(now)?;
        let mut snap = match ui_tree::language_window() {
            Some(w) => Snap {
                choosing: w.choosing,
                sel: w.sel,
                count: w.count,
                instant: true,
                ..Snap::default()
            },
            None => {
                ui_tree::language_actor()?;
                if !self.logged_fallback {
                    self.logged_fallback = true;
                    trace("window state not derived -- clip fallback (walks)");
                }
                let shown: Vec<Option<bool>> = ITEM_CLIPS
                    .iter()
                    .map(|c| ui_tree::clip_visible(layer, c))
                    .collect();
                let count = logic::count_from_items(&shown);
                let lit: Vec<Option<bool>> = EFFECT_CLIPS
                    .iter()
                    .map(|c| ui_tree::clip_visible(layer, c))
                    .collect();
                let sel = logic::current_from_effects(&lit, count);
                Snap {
                    choosing: sel.is_some(),
                    sel,
                    count,
                    instant: false,
                    ..Snap::default()
                }
            }
        };
        for (i, slot) in snap.rects.iter_mut().enumerate().take(snap.count) {
            let Some(clip) = ITEM_CLIPS.get(i) else {
                continue;
            };
            if ui_tree::clip_visible(layer, clip) != Some(true) {
                continue;
            }
            *slot = ui_tree::clip_draw_rect(layer, clip)
                .and_then(to_rect)
                .or_else(|| ui_tree::clip_box(layer, clip).and_then(to_rect));
        }
        Some(snap)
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
        if !snap.choosing {
            trace("tap ignored (not choosing)");
            return;
        }
        let hit = logic::hit(&snap.rects, snap.count, x, y).map(|i| (i, snap.sel == Some(i)));
        let side = attribution::attribute(ctx.sides, None, x);
        let tap = TapInfo {
            down_ms,
            now_ms: ctx.now_ms,
            side,
        };
        let plan = self.taps.plan(hit, tap, dep_of(out));
        match plan {
            Plan::Ignore(why) => {
                if touch_input::log_input() {
                    log_info!("TouchControls: language tap ignored ({:?})", why);
                }
            }
            Plan::Focus(item) => {
                let id = if snap.instant {
                    out.push_tracked(ActuationCmd::LanguageStep { target: item })
                } else {
                    match (
                        snap.sel.and_then(|s| logic::steps_to(s, item, snap.count)),
                        side,
                    ) {
                        (Some((step, count)), Some(side)) => {
                            let button = match step {
                                Step::Back => MenuButton::Left,
                                Step::Forward => MenuButton::Right,
                            };
                            out.push_tracked(ActuationCmd::MenuSteps {
                                side,
                                button,
                                count,
                            })
                        }
                        _ => None,
                    }
                };
                self.taps.focused(item, id, ctx.now_ms);
                trace(if id.is_some() {
                    "select"
                } else {
                    "select dropped"
                });
            }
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
                    log_info!("TouchControls: language START (P{})", side + 1);
                }
            }
        }
    }
}

impl Controller for Language {
    fn name(&self) -> &'static str {
        "language"
    }

    fn accepts(&self, scene: i32, _ctx: &FrameContext) -> bool {
        gates::language_accepts(scene)
    }

    fn on_event(&mut self, ev: &TouchEvent, ctx: &mut FrameContext, out: &mut ActuationQueue) {
        match *ev {
            TouchEvent::Down { contact, at, .. } => {
                self.down = Some((contact, ctx.now_ms));
                self.pressed = self
                    .snapshot(ctx.now_ms)
                    .filter(|s| s.choosing)
                    .and_then(|s| {
                        let i = logic::hit(&s.rects, s.count, at.x, at.y)?;
                        s.rects.get(i).copied().flatten().map(|r| (contact, r))
                    });
            }
            TouchEvent::Tap { contact, at } => {
                self.clear_press(contact);
                self.on_tap(contact, at.x, at.y, ctx, out);
            }
            TouchEvent::Cancel { contact } | TouchEvent::DragEnd { contact, .. } => {
                self.clear_press(contact)
            }
            TouchEvent::DragStart { contact, .. } | TouchEvent::LongPress { contact, .. } => {
                self.clear_press(contact)
            }
            _ => {}
        }
    }

    fn highlight(&self) -> Option<(f32, f32, f32, f32)> {
        self.pressed.map(|(_, r)| r)
    }

    fn reset(&mut self) {
        *self = Self {
            layer: self.layer,
            logged_fallback: self.logged_fallback,
            ..Self::default()
        };
    }
}

impl Language {
    fn clear_press(&mut self, contact: u32) {
        if self.pressed.is_some_and(|(c, _)| c == contact) {
            self.pressed = None;
        }
    }
}
