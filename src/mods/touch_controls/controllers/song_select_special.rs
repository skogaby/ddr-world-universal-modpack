//! Song select's special folders and side items (Step 23; sweep G-P1-6,
//! G-P1-7, G-P1-8, G-P1-12, G-P2-2, G-P2-3) — the game-facing half of
//! [`special_folders_logic`], driven by `song_select.rs`.
//!
//! - **Galaxy Brave** (music window): the cards are wheel items (tap =
//!   select, tap again = START = open the trial). While a trial is open its
//!   icon GridPanel is enabled, so its `GalaxyBraveIcon`s hit-test: a tap on
//!   an icon presses LEFT / RIGHT `|Δ|` times (the card's own handler
//!   re-sets the song and the brave values — never a grid select); a tap on
//!   the current icon presses START. Back (two-finger tap, right click, the
//!   BACK widget) is pinpad 7, which closes the trial.
//! - **Dan list** (music window, the wheel's current item a `GradePanel`):
//!   the nine Flash rows of `select_music_danrank`; a row tap presses UP /
//!   DOWN by its offset (the panel's own `refresh_dan_list` runs), the
//!   current row presses START.
//! - **Dan entrance** (the `DanEntrance` window): a tap on challenge / back
//!   / option selects that VirtualButton (the game's `find_nearest_valid`)
//!   and presses START only when the selection landed on it (a disabled
//!   back is skipped by the game and must not start the course).
//! - **Folder confirmation** (armed FolderFrame): a tap on `yes` / `no`
//!   presses LEFT / RIGHT then START; elsewhere the R27 rule stands.
//! - **Difficulty option row**: "options" → pinpad 9, "back" → pinpad 7, for
//!   the row's side.
//! - **Side items** (music, folder, difficulty and entrance windows): the
//!   header (record block) and the closed item → pinpad 1 (cycles the side
//!   item to the ten-key legend), the rival item → pinpad 0.
//! - **BACK widget**: while the music window's wheel has no
//!   FolderHeaderCard, a mod widget at the top of the wheel column presses
//!   pinpad 7 for the first human side.
//!
//! Every list press waits until the side's menu requests are idle (a Δ
//! planned from a list that has not caught up would overshoot). Every target
//! returns its rectangle for the press highlight. Clip layers come from
//! `song_select_clips` (found by their child clips, no offsets); classes
//! missing on a build (the Grade classes before 20260721) leave their
//! targets inert.

use crate::log_info;
use crate::services::input_manager;
use crate::services::touch_input;
use crate::services::ui_tree::{self, Budget, NodeRef, UiClass};

use super::super::actuation::{ActuationCmd, ActuationQueue, AfterCond, GridTarget, MenuButton};
use super::super::attribution;
use super::super::widgets_logic::{Body, Label, WidgetList, WidgetSpec};
use super::song_select_clips::{self as clips, Kind};
use super::song_select_logic::{Area, TapInfo, Window};
use super::special_folders_logic::{self as logic, SideItem, StepPlan};
use super::{FrameContext, WidgetId};

/// The BACK widget's id (other controllers' widgets use 1 and 0x1000..).
pub const BACK_WIDGET_ID: WidgetId = 0x4000;
/// Pinpad key of the ten-key legend's "back".
const BACK_KEY: usize = 7;
/// Minimum time between two STARTs of one side from these targets.
const START_INTERVAL_MS: u64 = 700;
/// How often the wheel is re-read for its FolderHeaderCard.
const HEADER_CHECK_MS: u64 = 250;
/// Wheel slots searched for the FolderHeaderCard (it leads the wheel).
const HEADER_SEARCH_SLOTS: usize = 8;

/// What a target does.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Target {
    Icon { grid: NodeRef, index: usize },
    DanRow { row: usize },
    Entrance { index: usize },
    Confirm { yes: bool },
    OptionItem { owner: usize, item: usize },
    Side { owner: usize, item: SideItem },
}

#[derive(Debug, Default)]
pub struct Special {
    start_ms: [Option<u64>; 2],
    /// The BACK widget's rectangle while shown.
    back: Option<Area>,
    back_checked_ms: Option<u64>,
}

impl Special {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn reset(&mut self) {
        *self = Self::new();
    }

    /// Per frame: the BACK widget's state (music window, no Back header).
    pub fn tick(&mut self, window: Window, music: Option<NodeRef>, now: u64) {
        if window != Window::Music {
            self.back = None;
            self.back_checked_ms = None;
            return;
        }
        if self
            .back_checked_ms
            .is_some_and(|t| now.saturating_sub(t) < HEADER_CHECK_MS)
        {
            return;
        }
        self.back_checked_ms = Some(now);
        let header = music.and_then(wheel_has_header);
        let shown = logic::back_widget_shown(true, header);
        let band = music
            .and_then(ui_tree::rect)
            .filter(|r| r.is_finite())
            .map(|r| (r.x0, r.y0, r.x1, r.y1));
        let back = band.filter(|_| shown).map(logic::back_widget_rect);
        if back.is_some() != self.back.is_some() {
            trace(format_args!(
                "BACK widget {}",
                if back.is_some() { "shown" } else { "hidden" }
            ));
        }
        self.back = back;
    }

    pub fn widgets(&self, out: &mut WidgetList) {
        if let Some(r) = self.back {
            out.push(WidgetSpec::new(
                BACK_WIDGET_ID,
                (r.0 as f32, r.1 as f32, r.2 as f32, r.3 as f32),
                Body::Secondary,
                Label::Back,
            ));
        }
    }

    /// A tap on one of this module's widgets; `false` when `id` is not one.
    pub fn on_widget(
        &mut self,
        id: WidgetId,
        ctx: &FrameContext,
        out: &mut ActuationQueue,
    ) -> bool {
        if id != BACK_WIDGET_ID {
            return false;
        }
        if self.back.is_none() {
            return true;
        }
        if let Some(side) = (0..2).find(|&s| ctx.sides.is_human(s)) {
            out.push(ActuationCmd::PinpadPulse {
                side,
                key: BACK_KEY,
            });
            trace(format_args!("BACK widget: P{} back", side + 1));
        }
        true
    }

    /// The rectangle of the special target a Down at `at` presses.
    pub fn press_rect(
        &self,
        window: Window,
        music: Option<NodeRef>,
        armed: bool,
        at: (f64, f64),
        sides: bool,
        ctx: &FrameContext,
    ) -> Option<Area> {
        target_at(window, music, armed, at, ctx.now_ms, sides)
            .filter(|(t, _)| match *t {
                Target::OptionItem { owner, .. } | Target::Side { owner, .. } => {
                    ctx.sides.is_human(owner)
                }
                _ => true,
            })
            .map(|(_, r)| r)
    }

    /// A tap the special targets of `window` take (`true` = consumed).
    /// `armed`: the folder confirmation is up; `entrance`: the dan entrance
    /// panel; `difficulty`: the DifficultyPanel; `sides`: the side-panel
    /// items instead of the window's own targets (see [`target_at`]).
    #[allow(clippy::too_many_arguments)]
    pub fn on_tap(
        &mut self,
        window: Window,
        music: Option<NodeRef>,
        entrance: Option<NodeRef>,
        difficulty: Option<NodeRef>,
        armed: bool,
        sides: bool,
        tap: TapInfo,
        ctx: &FrameContext,
        out: &mut ActuationQueue,
    ) -> bool {
        let Some((target, _)) = target_at(window, music, armed, tap.at, ctx.now_ms, sides) else {
            return false;
        };
        let x = tap.at.0 as f32;
        match target {
            Target::Icon { grid, index } => {
                let side = attribution::attribute(ctx.sides, None, x);
                let cur = ui_tree::grid_cur_index(grid);
                match (side, cur) {
                    (Some(side), Some(cur)) => {
                        let plan = logic::step_plan(index, cur);
                        self.run_steps(
                            side,
                            plan,
                            MenuButton::Left,
                            MenuButton::Right,
                            "trial icon",
                            ctx,
                            out,
                        );
                    }
                    _ => trace(format_args!("trial icon tap ignored (no side / list)")),
                }
            }
            Target::DanRow { row } => match attribution::attribute(ctx.sides, None, x) {
                Some(side) => {
                    let plan = logic::dan_row_plan(row);
                    self.run_steps(
                        side,
                        plan,
                        MenuButton::Up,
                        MenuButton::Down,
                        "dan row",
                        ctx,
                        out,
                    );
                }
                None => trace(format_args!("dan row tap ignored (no side)")),
            },
            Target::Entrance { index } => {
                let side = attribution::attribute(ctx.sides, None, x);
                match (side, entrance) {
                    (Some(side), Some(panel)) => self.entrance(panel, index, side, ctx, out),
                    _ => trace(format_args!("dan entrance tap ignored (no side / panel)")),
                }
            }
            Target::Confirm { yes } => match attribution::attribute(ctx.sides, None, x) {
                Some(side) => {
                    if !self.start_allowed(side, ctx.now_ms) {
                        trace(format_args!("confirmation tap ignored (too soon)"));
                        return true;
                    }
                    let button = if logic::confirm_moves_left(yes) {
                        MenuButton::Left
                    } else {
                        MenuButton::Right
                    };
                    out.push(ActuationCmd::MenuPulse { side, button });
                    out.push(ActuationCmd::MenuPulse {
                        side,
                        button: MenuButton::Start,
                    });
                    trace(format_args!(
                        "confirmation {}: P{} {:?} + START",
                        if yes { "yes" } else { "no" },
                        side + 1,
                        button
                    ));
                }
                None => trace(format_args!("confirmation tap ignored (no side)")),
            },
            Target::OptionItem { owner, item } => {
                if difficulty.and_then(ui_tree::difficulty_panel_active) == Some(false) {
                    trace(format_args!(
                        "option item tap ignored (panel not taking input)"
                    ));
                    return true;
                }
                let Some(key) = logic::option_item_key(item) else {
                    return true;
                };
                self.owned_pinpad(owner, key, x, "option item", ctx, out);
            }
            Target::Side { owner, item } => {
                self.owned_pinpad(owner, logic::side_item_key(item), x, "side item", ctx, out);
            }
        }
        true
    }

    fn start_allowed(&mut self, side: usize, now: u64) -> bool {
        let Some(last) = self.start_ms.get_mut(side) else {
            return false;
        };
        if last.is_some_and(|t| now.saturating_sub(t) < START_INTERVAL_MS) {
            return false;
        }
        *last = Some(now);
        true
    }

    /// A stepped-list plan for `side`: START, or `count` presses of
    /// `back` / `fwd`, once the side's earlier presses ran.
    #[allow(clippy::too_many_arguments)]
    fn run_steps(
        &mut self,
        side: usize,
        plan: Option<StepPlan>,
        back: MenuButton,
        fwd: MenuButton,
        what: &str,
        ctx: &FrameContext,
        out: &mut ActuationQueue,
    ) {
        if !ctx.sides.is_human(side) {
            trace(format_args!(
                "{} tap ignored (P{} not playing)",
                what,
                side + 1
            ));
            return;
        }
        if !input_manager::menu_requests_idle(side) {
            trace(format_args!("{} tap ignored (presses still running)", what));
            return;
        }
        match plan {
            Some(StepPlan::Start) => {
                if !self.start_allowed(side, ctx.now_ms) {
                    trace(format_args!("{} START ignored (too soon)", what));
                    return;
                }
                out.push(ActuationCmd::MenuPulse {
                    side,
                    button: MenuButton::Start,
                });
                trace(format_args!("{}: P{} START", what, side + 1));
            }
            Some(StepPlan::Steps { forward, count }) => {
                let button = if forward { fwd } else { back };
                out.push(if count <= 1 {
                    ActuationCmd::MenuPulse { side, button }
                } else {
                    ActuationCmd::MenuSteps {
                        side,
                        button,
                        count,
                    }
                });
                trace(format_args!(
                    "{}: P{} {:?} x{}",
                    what,
                    side + 1,
                    button,
                    count
                ));
            }
            None => trace(format_args!("{} tap ignored (too far)", what)),
        }
    }

    /// The dan entrance: select button `index`, START when it landed there.
    fn entrance(
        &mut self,
        panel: NodeRef,
        index: usize,
        side: usize,
        ctx: &FrameContext,
        out: &mut ActuationQueue,
    ) {
        if !ctx.sides.is_human(side) {
            trace(format_args!(
                "dan entrance tap ignored (P{} not playing)",
                side + 1
            ));
            return;
        }
        let Some(grid) = ui_tree::children(panel)
            .into_iter()
            .find(|c| ui_tree::class_of(*c) == UiClass::GridPanel)
        else {
            trace(format_args!("dan entrance tap ignored (no button grid)"));
            return;
        };
        if !self.start_allowed(side, ctx.now_ms) {
            trace(format_args!("dan entrance tap ignored (too soon)"));
            return;
        }
        let start = ActuationCmd::MenuPulse {
            side,
            button: MenuButton::Start,
        };
        if ui_tree::grid_cur_index(grid) == Some(index) {
            out.push(start);
            trace(format_args!(
                "dan entrance button {}: P{} START",
                index,
                side + 1
            ));
            return;
        }
        let child = ui_tree::grid_children(grid)
            .and_then(|items| items.into_iter().find(|i| i.index == index))
            .map(|i| i.node);
        let Some(child) = child else {
            trace(format_args!(
                "dan entrance button {} not in the grid",
                index
            ));
            return;
        };
        let id = out.push_tracked(ActuationCmd::GridSelect {
            target: GridTarget { grid, index, child },
        });
        if let Some(id) = id {
            out.push(ActuationCmd::After {
                id,
                when: AfterCond::Landed,
                then: Box::new(start),
            });
        }
        trace(format_args!(
            "dan entrance button {}: select + P{} START when it lands",
            index,
            side + 1
        ));
    }

    /// A pinpad key of an element owned by side `owner`.
    fn owned_pinpad(
        &mut self,
        owner: usize,
        key: usize,
        x: f32,
        what: &str,
        ctx: &FrameContext,
        out: &mut ActuationQueue,
    ) {
        let side =
            attribution::attribute(ctx.sides, Some(owner), x).filter(|s| ctx.sides.is_human(*s));
        let Some(side) = side else {
            trace(format_args!(
                "{} tap ignored (P{} not playing)",
                what,
                owner + 1
            ));
            return;
        };
        out.push(ActuationCmd::PinpadPulse { side, key });
        trace(format_args!("{}: P{} pinpad {}", what, side + 1, key));
    }
}

/// The special target under `at` in `window`, with its rectangle: the
/// window's own targets (`sides` false — checked before the wheel / slots)
/// or the side-panel items (`sides` true — checked after the legend).
fn target_at(
    window: Window,
    music: Option<NodeRef>,
    armed: bool,
    at: (f64, f64),
    now: u64,
    sides: bool,
) -> Option<(Target, Area)> {
    if sides {
        return match window {
            Window::Music | Window::Folder | Window::Difficulty | Window::DanEntrance if !armed => {
                side_hit(at, now)
            }
            _ => None,
        };
    }
    match window {
        Window::Music => music.and_then(|m| icon_hit(m, at).or_else(|| dan_row_hit(m, at, now))),
        Window::Folder if armed => confirm_hit(at, now),
        Window::Difficulty => option_hit(at, now),
        Window::DanEntrance => entrance_hit(at, now),
        _ => None,
    }
}

/// An open Galaxy Brave trial's icon under `at` (icons only hit-test while
/// the card's icon grid is enabled — the trial is open).
fn icon_hit(music: NodeRef, at: (f64, f64)) -> Option<(Target, Area)> {
    let mut budget = Budget::frame();
    let h = ui_tree::hit(music, at.0, at.1, &mut budget, |c| {
        c == UiClass::GalaxyBraveIcon
    })?;
    let grid = h
        .parent
        .filter(|_| h.parent_class == Some(UiClass::GridPanel))?;
    Some((
        Target::Icon {
            grid,
            index: h.index,
        },
        (h.rect.x0, h.rect.y0, h.rect.x1, h.rect.y1),
    ))
}

/// A dan-list row under `at` while the wheel's current item is the
/// GradePanel.
fn dan_row_hit(music: NodeRef, at: (f64, f64), now: u64) -> Option<(Target, Area)> {
    if wheel_current_class(music) != Some(UiClass::GradePanel) {
        return None;
    }
    let rows = clips::with_cache(|c| c.dan_rows(now)).unwrap_or_default();
    let (row, r) = logic::dan_row_hit(&rows, at)?;
    Some((Target::DanRow { row }, r))
}

fn entrance_hit(at: (f64, f64), now: u64) -> Option<(Target, Area)> {
    let rects = clips::with_cache(|c| c.targets(Kind::DanEntrance, logic::ENTRANCE_BUTTONS, now))?;
    rects.iter().enumerate().find_map(|(index, r)| {
        r.filter(|r| contains(*r, at))
            .map(|r| (Target::Entrance { index }, r))
    })
}

fn confirm_hit(at: (f64, f64), now: u64) -> Option<(Target, Area)> {
    let [yes, no] = clips::with_cache(|c| {
        c.targets(
            Kind::FolderConfirm,
            [logic::CONFIRM_YES, logic::CONFIRM_NO],
            now,
        )
    })?;
    if let Some(r) = yes.filter(|r| contains(*r, at)) {
        return Some((Target::Confirm { yes: true }, r));
    }
    no.filter(|r| contains(*r, at))
        .map(|r| (Target::Confirm { yes: false }, r))
}

fn option_hit(at: (f64, f64), now: u64) -> Option<(Target, Area)> {
    let items = clips::with_cache(|c| c.option_items(now)).unwrap_or_default();
    items
        .into_iter()
        .find(|(_, _, r)| contains(*r, at))
        .map(|(owner, item, r)| (Target::OptionItem { owner, item }, r))
}

fn side_hit(at: (f64, f64), now: u64) -> Option<(Target, Area)> {
    let items = clips::with_cache(|c| c.side_items(now)).unwrap_or_default();
    items
        .into_iter()
        .find(|(_, _, r)| contains(*r, at))
        .map(|(owner, item, r)| (Target::Side { owner, item }, r))
}

/// The class of the wheel's current item.
fn wheel_current_class(music: NodeRef) -> Option<UiClass> {
    let grid = ui_tree::music_panel_grid(music)?;
    let cur = ui_tree::grid_cur_index(grid)?;
    ui_tree::grid_items_around(grid, cur, 0)?
        .into_iter()
        .find(|i| i.index == cur)
        .map(|i| i.class)
}

/// Whether the wheel's leading slots hold a FolderHeaderCard (`None` when
/// the wheel could not be read or is empty).
fn wheel_has_header(music: NodeRef) -> Option<bool> {
    let grid = ui_tree::music_panel_grid(music)?;
    let items = ui_tree::grid_items_around(grid, HEADER_SEARCH_SLOTS, HEADER_SEARCH_SLOTS)?;
    if items.is_empty() {
        return None;
    }
    Some(items.iter().any(|i| i.class == UiClass::FolderHeaderCard))
}

/// The special clip targets on screen now (operator outlines).
pub fn clip_outlines(window: Window, now: u64) -> Vec<Area> {
    clips::with_cache(|c| {
        let mut v: Vec<Area> = c.side_items(now).into_iter().map(|t| t.2).collect();
        match window {
            Window::Difficulty => v.extend(c.option_items(now).into_iter().map(|t| t.2)),
            Window::DanEntrance => v.extend(
                c.targets(Kind::DanEntrance, logic::ENTRANCE_BUTTONS, now)
                    .into_iter()
                    .flatten(),
            ),
            _ => {}
        }
        v
    })
    .unwrap_or_default()
}

fn contains(r: Area, (x, y): (f64, f64)) -> bool {
    x >= r.0 && x < r.2 && y >= r.1 && y < r.3
}

fn trace(args: std::fmt::Arguments) {
    if touch_input::log_input() && !touch_input::redacted() {
        log_info!("TouchControls: song-select {}", args);
    }
}
