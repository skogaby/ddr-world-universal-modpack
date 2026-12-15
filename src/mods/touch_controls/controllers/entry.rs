//! e-amusement entry, scene 19 (design R60–R62, R66, R72, R73, §4.8
//! entry.rs; sweep G-P1-2, G-P1-3, G-P1-4, G-P1-5) — the decisions are in
//! [`super::entry_logic`], [`super::keyboard_walk`], [`super::region_walk`]
//! and, for the login cards' commit rule, [`super::select_taps`].
//!
//! Reads (game thread, at every Tap / secondary gesture):
//! `ui_tree::eam_windows` (both `EAmEntryWindowActor`s: side, step id,
//! sub-state, body layer, the login cards in the options sub-state, the
//! sign-up / transfer choice), `ui_tree::agreement_focus` and the body
//! layer's option clips (`button_signup` / `button_transfer`;
//! `btn_yes_no_usr`, YES on its left half).
//!
//! A touch acts on the window of its screen half, for that window's side:
//! login card → `GridSelect` (instant focus) / START on the focused card
//! (a quick double-tap queues the START behind the selection, R44);
//! two-choice option → LEFT / RIGHT, the focused option → START; advance,
//! NOENTRY and the 20250805 login prompt → START; the reader prompt / 2D
//! code → nothing, a two-finger tap or right-click → DOWN (cancel). Every
//! START goes through the R66 limiter (one per side per 500 ms, dropped
//! while a press of that side is in flight); presses are dropped while one
//! is in flight too. PIN steps: a tap on the card-number text = START
//! (G-P2-5; the digits, CLEAR and CANCEL are the touch pad's, `pad`).
//!
//! Dancer name (R72): a tap on a key (`keyboard_usr/key<name>_usr`) types it
//! at once — `NameKey` (cursor write + the game's relabel) then START, one
//! key at a time per side (the next cursor write waits for the previous
//! START's release, [`TypeQueue`]); without the relabel derivations, a
//! paced walk + START. The confirm window: an own-half tap = START
//! (G-P1-4). Region (R73): a tap on a region (`regionNN_usr`) = instant
//! focus through the game's `region_set_visible` (`RegionFocus`), the
//! focused one = START; a page arrow (`page_l_usr` / `page_r_usr`) or a
//! horizontal swipe (left = next page) = a paced walk to the arrow row +
//! START + UP; without the routine, or with an arrow lit, paced walks.
//!
//! **Privacy (R41).** Scene 19 is redacted: traces name the step kind and
//! the action class only — never coordinates, rectangles, the card or
//! option hit, or key indices. No press highlight is drawn (the feedback
//! visuals are off in redacted scenes anyway).
//!
//! Degradation: derivations missing → no windows → touch does nothing
//! here; a build without the card row's sub-state derivation ignores taps
//! on the login step; unreadable option clips → those taps do nothing.

use crate::core::entry_steps;
use crate::log_info;
use crate::services::input_manager;
use crate::services::touch_input::gesture::SecondaryBy;
use crate::services::touch_input::{self, ShapeSet, TouchEvent};
use crate::services::ui_tree::{self, EamWindow, ObjRef, Rect as UiRect, YesNo};

use super::super::actuation::{
    ActuationCmd, ActuationQueue, AfterCond, CmdId, CmdState, GridTarget, MenuButton, Outcome,
};
use super::super::gates;
use super::super::pad;
use super::entry_logic::{
    self as logic, Act, Choice, Focus, NameAct, NameSub, PressMemory, StartLimiter, StepKind,
    Target, Why,
};
use super::keyboard_walk::{self, KeyPlan, TypeQueue};
use super::region_walk::{self, PageDir, Press, RegionPlan, RegionState};
use super::select_taps::{inside, Dep, Plan, Rect, SelectTaps, TapInfo};
use super::{Controller, FrameContext};

// The pure step ids, pinned against the fingerprinted table.
const _: () = assert!(logic::ID_NOENTRY as usize == entry_steps::ID_NOENTRY);
const _: () = assert!(logic::ID_EAPASS_WAIT as usize == entry_steps::ID_EAPASS_WAIT);
const _: () = assert!(logic::ID_NEW_PASS_SELECT as usize == entry_steps::ID_NEW_PASS_SELECT);
const _: () = assert!(logic::ID_TRANSFER as usize == entry_steps::ID_TRANSFER);
const _: () = assert!(logic::ID_AGREEMENT as usize == entry_steps::ID_AGREEMENT);
const _: () = assert!(logic::ID_DANCER_NAME as usize == entry_steps::ID_DANCER_NAME);
const _: () = assert!(logic::ID_REGION as usize == entry_steps::ID_REGION);
// The pure key table is the one the derivation checks the build against.
const _: () = {
    let (a, b) = (keyboard_walk::KEY_CHARS, entry_steps::NAME_KEY_CHARS);
    let mut i = 0;
    while i < a.len() {
        assert!(a[i] == b[i]);
        i += 1;
    }
};

/// The sign-up / transfer buttons (`update_new_eapass_select_flow`).
const SIGNUP_CLIP: &str = "button_signup";
const TRANSFER_CLIP: &str = "button_transfer";

#[derive(Default)]
pub struct Entry {
    /// The login cards' commit rule, per side.
    taps: [SelectTaps<usize>; 2],
    limiter: StartLimiter,
    memory: PressMemory,
    down: Option<(u32, u64)>,
    logged_unavailable: bool,
    /// Keys waiting to be typed, per side, and the window they are for.
    typing: TypeQueue,
    typing_window: [Option<ObjRef>; 2],
    /// The last `NameKey` queued per side (the next waits until it ran).
    typing_cmd: [Option<CmdId>; 2],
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

/// R41: what may be said about a touch here.
fn trace(side: usize, kind: StepKind, what: &str) {
    if touch_input::log_input() {
        log_info!("TouchControls: entry P{} {:?}: {}", side + 1, kind, what);
    }
}

/// A dropped tap's reason, without what it hit (R41: only the step's own
/// state is named).
fn ignored(why: Why) -> &'static str {
    match why {
        Why::Inert => "tap ignored (step takes no touch)",
        Why::ReaderWait => "tap ignored (reader / 2D-code wait)",
        _ => "tap ignored",
    }
}

fn button(c: Choice) -> MenuButton {
    match c {
        Choice::First => MenuButton::Left,
        Choice::Second => MenuButton::Right,
    }
}

fn key_button(m: keyboard_walk::Move) -> MenuButton {
    match m {
        keyboard_walk::Move::Left => MenuButton::Left,
        keyboard_walk::Move::Right => MenuButton::Right,
        keyboard_walk::Move::Up => MenuButton::Up,
        keyboard_walk::Move::Down => MenuButton::Down,
    }
}

fn region_button(p: Press) -> MenuButton {
    match p {
        Press::Left => MenuButton::Left,
        Press::Right => MenuButton::Right,
        Press::Up => MenuButton::Up,
        Press::Down => MenuButton::Down,
        Press::Start => MenuButton::Start,
    }
}

fn region_state(w: &EamWindow) -> Option<RegionState> {
    let c = w.region.filter(|c| c.choosing)?;
    Some(RegionState {
        index: c.index,
        row: c.row,
        page: c.page,
        count: c.count,
    })
}

impl Entry {
    pub fn new() -> Self {
        Self::default()
    }

    /// The window of `side` (`None` off the entry screen).
    fn window(&mut self, side: usize) -> Option<EamWindow> {
        let w = ui_tree::eam_windows().into_iter().find(|w| w.side == side);
        if w.is_none() && !self.logged_unavailable {
            self.logged_unavailable = true;
            if touch_input::log_input() {
                log_info!(
                    "TouchControls: entry {}",
                    if ui_tree::eam_available() {
                        "windows not read -- touch inactive"
                    } else {
                        "derivations missing -- touch inactive"
                    }
                );
            }
        }
        w
    }

    fn kind(w: &EamWindow) -> StepKind {
        let legacy = ui_tree::eam_family().is_some_and(|f| f.login_legacy);
        logic::step_kind(w.step, w.live, legacy)
    }

    /// What a tap at `(x, y)` hits in `w` and the two-choice focus.
    fn target(w: &EamWindow, kind: StepKind, x: f32, y: f32) -> (Target, Focus) {
        match kind {
            StepKind::Login => {
                let hit = w.login.as_ref().and_then(|row| {
                    row.cards
                        .iter()
                        .rev()
                        .find(|c| c.visible && to_rect(c.rect).is_some_and(|r| inside(r, x, y)))
                });
                let t = hit.map_or(Target::Nothing, |c| Target::Card {
                    index: c.index,
                    enabled: c.enabled,
                });
                (t, Focus::Unknown)
            }
            StepKind::SignUpOrTransfer => {
                let Some(layer) = w.body_layer else {
                    return (Target::Nothing, Focus::Unknown);
                };
                let hit = [
                    (Choice::First, SIGNUP_CLIP),
                    (Choice::Second, TRANSFER_CLIP),
                ]
                .into_iter()
                .find(|(_, clip)| {
                    ui_tree::clip_draw_rect(layer, clip)
                        .and_then(to_rect)
                        .is_some_and(|r| inside(r, x, y))
                })
                .map(|(c, _)| c);
                (
                    hit.map_or(Target::Nothing, Target::Option),
                    logic::signup_focus(w.choice),
                )
            }
            StepKind::Agreement => {
                let Some(layer) = w.body_layer else {
                    return (Target::Nothing, Focus::Unknown);
                };
                let hit = ui_tree::clip_draw_rect(layer, ui_tree::eam_entry::AGREEMENT_CLIP)
                    .and_then(to_rect)
                    .and_then(|r| logic::half_choice(r, x, y));
                let focus = match ui_tree::agreement_focus(layer) {
                    Some(YesNo::Neither) => Focus::Neither,
                    Some(YesNo::Yes) => Focus::On(Choice::First),
                    Some(YesNo::No) => Focus::On(Choice::Second),
                    None => Focus::Unknown,
                };
                (hit.map_or(Target::Nothing, Target::Option), focus)
            }
            StepKind::Pin => {
                let hit = w.body_layer.is_some_and(|layer| {
                    ui_tree::clip_box(layer, pad::CARD_NUMBER_CLIP)
                        .and_then(to_rect)
                        .is_some_and(|r| inside(r, x, y))
                });
                let t = if hit {
                    Target::CardNumber
                } else {
                    Target::Nothing
                };
                (t, Focus::Unknown)
            }
            _ => (Target::Nothing, Focus::Unknown),
        }
    }

    fn start(&mut self, side: usize, kind: StepKind, now: u64, out: &mut ActuationQueue) {
        if !self
            .limiter
            .try_start(side, now, input_manager::menu_requests_idle(side))
        {
            trace(side, kind, "START dropped (rate limit / press in flight)");
            return;
        }
        if out.push(ActuationCmd::MenuPulse {
            side,
            button: MenuButton::Start,
        }) {
            trace(side, kind, "START");
        }
    }

    fn pulse(
        &mut self,
        side: usize,
        kind: StepKind,
        b: MenuButton,
        out: &mut ActuationQueue,
    ) -> bool {
        if !input_manager::menu_requests_idle(side) {
            trace(side, kind, "press dropped (in flight)");
            return false;
        }
        let ok = out.push(ActuationCmd::MenuPulse { side, button: b });
        if ok {
            trace(side, kind, "press");
        }
        ok
    }

    fn card(
        &mut self,
        w: &EamWindow,
        index: usize,
        down_ms: u64,
        ctx: &FrameContext,
        out: &mut ActuationQueue,
    ) {
        let side = w.side;
        let Some(row) = w.login.as_ref() else {
            return;
        };
        let Some(card) = row.cards.iter().find(|c| c.index == index) else {
            return;
        };
        let Some(taps) = self.taps.get_mut(side) else {
            return;
        };
        let tap = TapInfo {
            down_ms,
            now_ms: ctx.now_ms,
            side: Some(side),
        };
        match taps.plan(Some((index, row.cur == Some(index))), tap, dep_of(out)) {
            Plan::Ignore(why) => trace(side, StepKind::Login, &format!("tap ignored ({why:?})")),
            Plan::Focus(_) => {
                let id = out.push_tracked(ActuationCmd::GridSelect {
                    target: GridTarget {
                        grid: row.grid,
                        index,
                        child: card.node,
                    },
                });
                taps.focused(index, id, ctx.now_ms);
                trace(side, StepKind::Login, "focus");
            }
            Plan::Commit { behind, .. } => {
                if !self.limiter.try_start(
                    side,
                    ctx.now_ms,
                    input_manager::menu_requests_idle(side),
                ) {
                    trace(
                        side,
                        StepKind::Login,
                        "START dropped (rate limit / press in flight)",
                    );
                    return;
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
                if out.push(cmd) {
                    trace(side, StepKind::Login, "START");
                }
            }
        }
    }

    /// Paced presses for `side` (runs of one button), all queued at once;
    /// false when a press is in flight or the pacer refused one.
    fn presses(
        &mut self,
        side: usize,
        kind: StepKind,
        runs: impl IntoIterator<Item = (MenuButton, u32)>,
        out: &mut ActuationQueue,
    ) -> bool {
        if !input_manager::menu_requests_idle(side) {
            trace(side, kind, "press dropped (in flight)");
            return false;
        }
        for (button, count) in runs {
            let cmd = match count {
                0 => continue,
                1 => ActuationCmd::MenuPulse { side, button },
                count => ActuationCmd::MenuSteps {
                    side,
                    button,
                    count,
                },
            };
            if !out.push(cmd) {
                return false;
            }
        }
        trace(side, kind, "walk");
        true
    }

    /// The keyboard cell under `(x, y)` (visible key clips only: the empty
    /// cells are hidden).
    fn key_at(w: &EamWindow, x: f32, y: f32) -> Option<usize> {
        let layer = w.body_layer?;
        keyboard_walk::hit_cells().find(|&i| {
            ui_tree::clip_draw_rect(layer, &keyboard_walk::key_clip(i))
                .and_then(to_rect)
                .is_some_and(|r| inside(r, x, y))
        })
    }

    /// The region or page arrow under `(x, y)`.
    fn region_target(w: &EamWindow, s: &RegionState, x: f32, y: f32) -> region_walk::Target {
        let Some(layer) = w.body_layer else {
            return region_walk::Target::Nothing;
        };
        let hit = |clip: &str| {
            ui_tree::clip_draw_rect(layer, clip)
                .and_then(to_rect)
                .is_some_and(|r| inside(r, x, y))
        };
        if let Some(i) = (0..s.on_page()).find(|&i| hit(&region_walk::region_clip(i as usize))) {
            return region_walk::Target::Region(i);
        }
        if hit(region_walk::PREV_CLIP) {
            return region_walk::Target::Arrow(PageDir::Prev);
        }
        if hit(region_walk::NEXT_CLIP) {
            return region_walk::Target::Arrow(PageDir::Next);
        }
        region_walk::Target::Nothing
    }

    fn on_name_tap(
        &mut self,
        w: &EamWindow,
        x: f32,
        y: f32,
        ctx: &FrameContext,
        out: &mut ActuationQueue,
    ) {
        let (side, kind) = (w.side, StepKind::Name);
        let Some(n) = w.name else {
            trace(side, kind, "tap ignored (derivations missing)");
            return;
        };
        let sub = if n.keyboard {
            NameSub::Keyboard
        } else if n.confirm {
            NameSub::Confirm
        } else {
            NameSub::Other
        };
        let key = match sub {
            NameSub::Keyboard => Self::key_at(w, x, y),
            _ => None,
        };
        match logic::plan_name(sub, n.active, key) {
            NameAct::Ignore(why) => trace(side, kind, ignored(why)),
            NameAct::Start => self.start(side, kind, ctx.now_ms, out),
            NameAct::Key(k) => {
                let instant = ui_tree::name_instant_available() && w.body_layer.is_some();
                match keyboard_walk::plan_key(n.cursor, k, instant) {
                    KeyPlan::Instant { key } => {
                        if self.typing_window.get(side).copied().flatten() != Some(w.actor) {
                            self.typing.clear(side);
                        }
                        if let Some(slot) = self.typing_window.get_mut(side) {
                            *slot = Some(w.actor);
                        }
                        if self.typing.push(side, key) {
                            trace(side, kind, "key");
                            self.pump(side, out);
                        } else {
                            trace(side, kind, "key dropped (queue full)");
                        }
                    }
                    KeyPlan::Walk { moves } => {
                        let runs = moves
                            .into_iter()
                            .map(|(m, n)| (key_button(m), n))
                            .chain([(MenuButton::Start, 1)]);
                        self.presses(side, kind, runs, out);
                    }
                    KeyPlan::Ignore => trace(side, kind, ignored(Why::NoTarget)),
                }
            }
        }
    }

    /// Type `side`'s next queued key once its previous START is released:
    /// the cursor write + relabel, then START behind it.
    fn pump(&mut self, side: usize, out: &mut ActuationQueue) {
        let waiting = self
            .typing_cmd
            .get(side)
            .copied()
            .flatten()
            .is_some_and(|id| out.state(id) == CmdState::Queued);
        let Some(actor) = self.typing_window.get(side).copied().flatten() else {
            return;
        };
        if waiting {
            return;
        }
        let Some(key) = self
            .typing
            .pop_ready(side, input_manager::menu_requests_idle(side))
        else {
            return;
        };
        let Some(id) = out.push_tracked(ActuationCmd::NameKey { actor, side, key }) else {
            return;
        };
        out.push(ActuationCmd::After {
            id,
            when: AfterCond::Succeeded,
            then: Box::new(ActuationCmd::MenuPulse {
                side,
                button: MenuButton::Start,
            }),
        });
        if let Some(slot) = self.typing_cmd.get_mut(side) {
            *slot = Some(id);
        }
    }

    fn on_region_tap(
        &mut self,
        w: &EamWindow,
        x: f32,
        y: f32,
        ctx: &FrameContext,
        out: &mut ActuationQueue,
    ) {
        let (side, kind) = (w.side, StepKind::Region);
        let Some(s) = region_state(w) else {
            trace(side, kind, ignored(Why::Inert));
            return;
        };
        let target = Self::region_target(w, &s, x, y);
        let instant = ui_tree::region_instant_available();
        self.region_plan(
            side,
            w.actor,
            region_walk::plan_tap(s, target, instant),
            ctx,
            out,
        );
    }

    fn region_plan(
        &mut self,
        side: usize,
        actor: ObjRef,
        plan: RegionPlan,
        ctx: &FrameContext,
        out: &mut ActuationQueue,
    ) {
        let kind = StepKind::Region;
        match plan {
            RegionPlan::Ignore => trace(side, kind, ignored(Why::NoTarget)),
            RegionPlan::Start => self.start(side, kind, ctx.now_ms, out),
            RegionPlan::Instant { index } => {
                if !input_manager::menu_requests_idle(side) {
                    trace(side, kind, "focus dropped (press in flight)");
                } else if out.push(ActuationCmd::RegionFocus { actor, side, index }) {
                    trace(side, kind, "focus");
                }
            }
            RegionPlan::Presses(p) => {
                let runs = p.into_iter().map(|(b, n)| (region_button(b), n));
                self.presses(side, kind, runs, out);
            }
        }
    }

    fn on_swipe(
        &mut self,
        x: f32,
        dir: touch_input::gesture::Direction,
        ctx: &FrameContext,
        out: &mut ActuationQueue,
    ) {
        use touch_input::gesture::Direction as D;
        let Some(side) = logic::window_side(x, ctx.sides.bot) else {
            return;
        };
        let Some(w) = self.window(side) else {
            return;
        };
        if Self::kind(&w) != StepKind::Region {
            return;
        }
        let page = match dir {
            D::Left => PageDir::Next,
            D::Right => PageDir::Prev,
            D::Up | D::Down => return,
        };
        let Some(s) = region_state(&w) else {
            return;
        };
        self.region_plan(side, w.actor, region_walk::plan_page(s, page), ctx, out);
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
        let Some(side) = logic::window_side(x, ctx.sides.bot) else {
            return;
        };
        let Some(w) = self.window(side) else {
            return;
        };
        let kind = Self::kind(&w);
        match kind {
            StepKind::Name => return self.on_name_tap(&w, x, y, ctx, out),
            StepKind::Region => return self.on_region_tap(&w, x, y, ctx, out),
            _ => {}
        }
        let visit = (w.step, w.sub);
        let (target, focus) = Self::target(&w, kind, x, y);
        let pressed = self.memory.get(side, visit);
        match logic::plan_tap(kind, w.in_login_options, target, focus, pressed) {
            Act::Ignore(why) => trace(side, kind, ignored(why)),
            Act::Start => self.start(side, kind, ctx.now_ms, out),
            Act::Press(c) => {
                if self.pulse(side, kind, button(c), out) {
                    self.memory.set(side, visit, c);
                }
            }
            Act::Down => {
                self.pulse(side, kind, MenuButton::Down, out);
            }
            Act::Card(index) => self.card(&w, index, down_ms, ctx, out),
        }
    }

    fn on_secondary(
        &mut self,
        x: f32,
        by: SecondaryBy,
        ctx: &FrameContext,
        out: &mut ActuationQueue,
    ) {
        let Some(side) = logic::window_side(x, ctx.sides.bot) else {
            return;
        };
        let Some(w) = self.window(side) else {
            return;
        };
        let kind = Self::kind(&w);
        match logic::plan_secondary(kind, w.in_login_options) {
            Act::Down => {
                if self.pulse(side, kind, MenuButton::Down, out) {
                    trace(
                        side,
                        kind,
                        match by {
                            SecondaryBy::RightClick => "cancel (right click)",
                            SecondaryBy::TwoFingerTap => "cancel (two-finger tap)",
                        },
                    );
                }
            }
            act => trace(side, kind, &format!("secondary ignored ({act:?})")),
        }
    }
}

impl Controller for Entry {
    fn name(&self) -> &'static str {
        "entry"
    }

    fn accepts(&self, scene: i32, _ctx: &FrameContext) -> bool {
        gates::entry_accepts(scene)
    }

    fn shapes(&self) -> ShapeSet {
        // A moved contact is a swipe or nothing (the region pages).
        ShapeSet {
            two_finger_tap: true,
            swipe: true,
            ..ShapeSet::TAP_ONLY
        }
    }

    fn tick(&mut self, _now_ms: u64, _ctx: &mut FrameContext, out: &mut ActuationQueue) {
        for side in 0..2 {
            if self.typing.is_empty(side) {
                continue;
            }
            let at_keyboard = self.window(side).is_some_and(|w| {
                Some(w.actor) == self.typing_window.get(side).copied().flatten()
                    && w.name.is_some_and(|n| n.keyboard && n.active)
            });
            if at_keyboard {
                self.pump(side, out);
            } else {
                self.typing.clear(side);
            }
        }
    }

    fn on_event(&mut self, ev: &TouchEvent, ctx: &mut FrameContext, out: &mut ActuationQueue) {
        match *ev {
            TouchEvent::Down { contact, .. } => self.down = Some((contact, ctx.now_ms)),
            TouchEvent::Tap { contact, at } => self.on_tap(contact, at.x, at.y, ctx, out),
            TouchEvent::Secondary { at, by } => self.on_secondary(at.x, by, ctx, out),
            TouchEvent::Swipe { start, dir, .. } => self.on_swipe(start.x, dir, ctx, out),
            _ => {}
        }
    }

    fn reset(&mut self) {
        *self = Self {
            limiter: self.limiter,
            logged_unavailable: self.logged_unavailable,
            ..Self::default()
        };
    }
}
