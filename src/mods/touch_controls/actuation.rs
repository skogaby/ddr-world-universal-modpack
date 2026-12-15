//! The actuation queue (design §4.3 actuation.rs, §5.2, §5.4, R15–R17, R44).
//!
//! Controllers never touch the game directly: they push [`ActuationCmd`]s
//! into an [`ActuationQueue`], and [`Executor::drain`] runs them on the
//! game thread once per frame, from the router's frame callback right after
//! the `touch_input` drain (the v1 scheduling seam, R16 — the Step 5 spike
//! ran grid selections from it on the Mac without a glitch; see the
//! feature's `progress.md`).
//!
//! Commands:
//! - menu buttons through `input_manager`'s paced producer API (R40, R17
//!   timing there; [`ActuationCmd::MenuCombo`] = two buttons on one poll),
//!   pinpad keys through its pulses, [`ActuationCmd::CardScan`] through its
//!   card episode (the touch pad's INSERT CARD, R70);
//! - [`ActuationCmd::GridSelect`] — the game's own `find_nearest_valid`
//!   through `ui_tree::select_grid_child`, which re-validates the target
//!   first (§5.4) and drops it when anything changed;
//! - [`ActuationCmd::MoveSound`] — the wheel's move sound
//!   ([`semantic::play_move_sound`]; silent when unresolved), and
//!   [`ActuationCmd::FolderSwitchSound`] — the folder window's;
//! - [`ActuationCmd::After`] — run `then` only when an earlier command
//!   succeeded ([`AfterCond::Succeeded`]), changed the selection
//!   ([`AfterCond::Changed`]) or left the grid on exactly its target
//!   ([`AfterCond::Landed`] — `find_nearest_valid` falls back to the
//!   nearest selectable child when the target is not): the START a
//!   double-tap queues behind its selection (R44), the move sound behind a
//!   selection that moved, an overlay key behind the row it is meant for;
//! - [`ActuationCmd::ComponentKey`] — one logical key to one Component
//!   through the game's own `send_key_event` after the dispatcher's gates
//!   ([`semantic::send_component_key`], R46), optionally only while the
//!   FilterPanel's focus is on a given grid; [`ActuationCmd::FilterToCategories`]
//!   — the panel's own LEFT until its focus is back on the category grid
//!   (R51); [`ActuationCmd::ResultTab`] — a result window's tab jump
//!   through the game's own tab step (R57); [`ActuationCmd::LanguageStep`]
//!   — the language window's selection moved with the game's own
//!   `lang_select_switch`, all steps in one frame (R56, A6);
//!   [`ActuationCmd::NameKey`] — the dancer-name cursor moved to a key with
//!   the game's relabel ([`semantic::type_name_key`], R72);
//!   [`ActuationCmd::RegionFocus`] — the region cursor moved through the
//!   game's `region_set_visible` (`ui_tree::region_focus`, R73);
//!   [`ActuationCmd::PaymentCursor`] — a payment window's cursor moved to
//!   an item with the game's own step routine, all steps in one frame
//!   (`ui_tree::payment_jump`, R67, A6); [`ActuationCmd::OptionTabJump`]
//!   — an options tab cursor moved onto a tab with one call of the game's
//!   `move_cursor` (`ui_tree::option_tab_jump`, R93), the LEFT / RIGHT walk
//!   when that is refused.
//!
//! Every queued command gets a [`CmdId`]; once run, its [`Outcome`] stays
//! readable through [`ActuationQueue::state`] for the last
//! [`OUTCOME_SLOTS`] commands, so a controller can tell whether its
//! pending focus actually landed. A scene change clears both.
//!
//! Every trace line is gated on `log_input` and carries no key index, side
//! or target while `touch_input::redacted()` (R41).

use crate::log_info;
use crate::services::ui_tree::{self, NodeRef, ObjRef};
use crate::services::{input_manager, touch_input};

use super::controllers::{options_logic, payment_logic};
use super::semantic;

pub use crate::services::input_manager::MenuButton;

/// Commands queued per frame; further pushes are dropped.
const QUEUE_CAP: usize = 32;
/// Highest pinpad index (`10` = "00").
const MAX_PINPAD_KEY: usize = 10;
/// Outcomes remembered.
pub const OUTCOME_SLOTS: usize = 16;

/// A queued command's id (never reused within a boot).
pub type CmdId = u32;

/// One grid selection: the grid, the child slot and the child seen at
/// hit-test time (identity check at execution).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GridTarget {
    pub grid: NodeRef,
    pub index: usize,
    pub child: NodeRef,
}

/// When an [`ActuationCmd::After`] runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AfterCond {
    /// The dependency ran (a selection that did not move counts).
    Succeeded,
    /// The dependency moved the selection.
    Changed,
    /// The dependency ran and, for a selection, left the grid on its
    /// target index.
    Landed,
}

/// A state a [`ActuationCmd::ComponentKey`] requires of its window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyRequire {
    None,
    /// The window is a FilterPanel taking input whose focus is on the
    /// category grid (`true`) / the item grid (`false`).
    FilterFocus(bool),
}

/// What a command did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Ran (button requests, sounds).
    Done,
    /// A selection that moved the grid's current index.
    Changed,
    /// A selection that left the current index where it was.
    Unchanged,
    /// Not run (stale target, busy window, refused request, failed
    /// dependency).
    Dropped,
}

impl Outcome {
    pub fn succeeded(self) -> bool {
        self != Outcome::Dropped
    }
}

/// A command's progress.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CmdState {
    Queued,
    Ran(Outcome),
    /// Never queued, forgotten, or cleared by a scene change.
    Unknown,
}

/// One game action.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ActuationCmd {
    /// A short press of a menu button for `side`.
    MenuPulse { side: usize, button: MenuButton },
    /// A press held for `ms`.
    MenuHold {
        side: usize,
        button: MenuButton,
        ms: u32,
    },
    /// `count` paced presses (≥ 100 ms apart).
    MenuSteps {
        side: usize,
        button: MenuButton,
        count: u32,
    },
    /// One pinpad key tap (`0..=9`, `10` = "00").
    PinpadPulse { side: usize, key: usize },
    /// `first` and `second` pressed on the same poll (the PIN cancel).
    MenuCombo {
        side: usize,
        first: MenuButton,
        second: MenuButton,
    },
    /// A card scan with `uid` for `side` (never traced with its uid).
    CardScan { side: usize, uid: [u8; 8] },
    /// Select a grid child (`find_nearest_valid`, §5.4).
    GridSelect { target: GridTarget },
    /// The song wheel's move sound.
    MoveSound,
    /// The folder window's switch sound.
    FolderSwitchSound,
    /// Logical `key` for `side` straight to `target` (`send_key_event`),
    /// only while `target` is inside the effectively enabled `within`, the
    /// dispatcher takes input for `side` and `require` holds (R46).
    ComponentKey {
        target: NodeRef,
        within: NodeRef,
        key: i32,
        side: usize,
        require: KeyRequire,
    },
    /// A touch selection moved an options form's row grid: let
    /// `options_scroll` sync its Mods-tab highlight (R50).
    OptionsRowSelected { grid: NodeRef },
    /// Give a FilterPanel's focus back to its category grid with the
    /// panel's own LEFT (at most a few, until the focus flips; R51).
    FilterToCategories { panel: NodeRef, side: usize },
    /// Jump `side`'s result window to tab `index` (the game's own tab step,
    /// `ui_tree::result_move_tab`; R57).
    ResultTab { side: usize, index: usize },
    /// Move the language window's selection to item `target` with the
    /// game's own step, |Δ| times in one frame (`ui_tree::language_jump`;
    /// R56, A6). Δ is taken from the live selection when it runs.
    LanguageStep { target: usize },
    /// Move `side`'s dancer-name cursor to keyboard cell `key` and relabel
    /// as the game does (R72; START follows through an `After`).
    NameKey {
        actor: ObjRef,
        side: usize,
        key: usize,
    },
    /// Focus region `index` of `side`'s page through the game's highlight
    /// routine (R73).
    RegionFocus {
        actor: ObjRef,
        side: usize,
        index: i32,
    },
    /// Move payment window `window`'s cursor to `target` (item index, -1 =
    /// return) with the game's own step, planned from the live cursor when
    /// it runs (R67, A6). Never buys: START is a separate command.
    PaymentCursor { window: ObjRef, target: i32 },
    /// Move OptionTab `tab`'s cursor onto tab `target` with one call of the
    /// game's `move_cursor`, planned from the live cursor when it runs
    /// (R93); when that is refused, `walk` LEFT (−) / RIGHT (+) presses for
    /// `side` instead (the R82 walk).
    OptionTabJump {
        tab: NodeRef,
        side: usize,
        target: u32,
        walk: i32,
    },
    /// `then` once command `id` ran and `when` holds.
    After {
        id: CmdId,
        when: AfterCond,
        then: Box<ActuationCmd>,
    },
}

/// Commands produced this frame, in order, plus recent outcomes.
#[derive(Debug, Default)]
pub struct ActuationQueue {
    cmds: Vec<(CmdId, ActuationCmd)>,
    next_id: CmdId,
    outcomes: [(CmdId, Option<Outcome>); OUTCOME_SLOTS],
    /// Per outcome slot: the command left its target as asked
    /// ([`AfterCond::Landed`]).
    landed: [bool; OUTCOME_SLOTS],
    next_slot: usize,
}

impl ActuationQueue {
    pub fn new() -> Self {
        Self::default()
    }

    /// Queue a command; false (dropped) when the frame's queue is full.
    pub fn push(&mut self, cmd: ActuationCmd) -> bool {
        self.push_tracked(cmd).is_some()
    }

    /// Queue a command and return its id (`None` = dropped, queue full).
    pub fn push_tracked(&mut self, cmd: ActuationCmd) -> Option<CmdId> {
        if self.cmds.len() >= QUEUE_CAP {
            return None;
        }
        self.next_id = self.next_id.wrapping_add(1).max(1);
        let id = self.next_id;
        self.cmds.push((id, cmd));
        Some(id)
    }

    /// Where command `id` is.
    pub fn state(&self, id: CmdId) -> CmdState {
        if self.cmds.iter().any(|(i, _)| *i == id) {
            return CmdState::Queued;
        }
        match self.outcomes.iter().find(|(i, _)| *i == id && id != 0) {
            Some((_, Some(o))) => CmdState::Ran(*o),
            _ => CmdState::Unknown,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.cmds.is_empty()
    }

    /// Drop queued commands and remembered outcomes (scene change).
    pub fn clear(&mut self) {
        self.cmds.clear();
        self.outcomes = [(0, None); OUTCOME_SLOTS];
        self.landed = [false; OUTCOME_SLOTS];
    }

    fn record(&mut self, id: CmdId, outcome: Outcome, landed: bool) {
        if let Some(slot) = self.outcomes.get_mut(self.next_slot) {
            *slot = (id, Some(outcome));
        }
        if let Some(l) = self.landed.get_mut(self.next_slot) {
            *l = landed;
        }
        self.next_slot = (self.next_slot + 1) % OUTCOME_SLOTS;
    }

    fn landed(&self, id: CmdId) -> bool {
        id != 0
            && self
                .outcomes
                .iter()
                .zip(self.landed.iter())
                .any(|((i, o), l)| *i == id && o.is_some() && *l)
    }

    fn outcome(&self, id: CmdId) -> Option<Outcome> {
        match self.state(id) {
            CmdState::Ran(o) => Some(o),
            _ => None,
        }
    }
}

/// Runs queued commands (game thread).
pub struct Executor;

impl Executor {
    /// Execute and empty `queue`, recording each outcome.
    pub fn drain(queue: &mut ActuationQueue) {
        let cmds = std::mem::take(&mut queue.cmds);
        for (id, cmd) in cmds {
            let (outcome, landed) = execute(&cmd, queue);
            trace(&cmd, outcome);
            queue.record(id, outcome, landed);
        }
    }
}

fn done(ok: bool) -> Outcome {
    if ok {
        Outcome::Done
    } else {
        Outcome::Dropped
    }
}

/// Run one command: its outcome, and whether it left its target as asked.
fn execute(cmd: &ActuationCmd, queue: &ActuationQueue) -> (Outcome, bool) {
    if let ActuationCmd::GridSelect { target } = *cmd {
        return match ui_tree::select_grid_child(target.grid, target.index, target.child) {
            Ok(s) => (
                if s.changed() {
                    Outcome::Changed
                } else {
                    Outcome::Unchanged
                },
                s.after == Some(target.index),
            ),
            Err(reason) => {
                trace_reject(reason);
                (Outcome::Dropped, false)
            }
        };
    }
    if let ActuationCmd::After { id, when, ref then } = *cmd {
        let ready = match (queue.outcome(id), when) {
            (Some(o), AfterCond::Succeeded) => o.succeeded(),
            (Some(o), AfterCond::Changed) => o == Outcome::Changed,
            (Some(o), AfterCond::Landed) => o.succeeded() && queue.landed(id),
            (None, _) => false,
        };
        if !ready {
            return (Outcome::Dropped, false);
        }
        // The dependent's own outcome (and landing) stand for the After.
        let (o, landed) = execute(then, queue);
        trace(then, o);
        return (o, landed);
    }
    let o = execute_other(cmd);
    (o, o.succeeded())
}

fn execute_other(cmd: &ActuationCmd) -> Outcome {
    match *cmd {
        ActuationCmd::MenuPulse { side, button } => {
            done(input_manager::request_menu_pulse(side, button))
        }
        ActuationCmd::MenuHold { side, button, ms } => {
            done(input_manager::request_menu_hold(side, button, ms))
        }
        ActuationCmd::MenuSteps {
            side,
            button,
            count,
        } => done(input_manager::request_menu_steps(side, button, count)),
        ActuationCmd::PinpadPulse { side, key } => {
            if side >= 2 || key > MAX_PINPAD_KEY {
                return Outcome::Dropped;
            }
            input_manager::request_pinpad_pulse(side, key);
            Outcome::Done
        }
        ActuationCmd::MenuCombo {
            side,
            first,
            second,
        } => done(input_manager::request_menu_combo(side, first, second)),
        ActuationCmd::CardScan { side, uid } => {
            if side >= 2 {
                return Outcome::Dropped;
            }
            input_manager::request_card_scan(side, uid);
            Outcome::Done
        }
        // Handled by `execute`.
        ActuationCmd::GridSelect { .. } => Outcome::Dropped,
        ActuationCmd::MoveSound => done(semantic::play_move_sound()),
        ActuationCmd::FolderSwitchSound => done(semantic::play_folder_switch_sound()),
        ActuationCmd::ComponentKey {
            target,
            within,
            key,
            side,
            require,
        } => {
            if !requirement_holds(within, require) {
                trace_key_reject("requirement");
                return Outcome::Dropped;
            }
            match semantic::send_component_key(target, within, key, side) {
                Ok(()) => Outcome::Done,
                Err(r) => {
                    trace_key_reject(r.name());
                    Outcome::Dropped
                }
            }
        }
        ActuationCmd::OptionsRowSelected { grid } => {
            if ui_tree::class_of(grid) != ui_tree::UiClass::GridPanel {
                return Outcome::Dropped;
            }
            crate::services::options_scroll::after_touch_select(grid.ptr() as *mut u8);
            Outcome::Done
        }
        ActuationCmd::FilterToCategories { panel, side } => {
            done(semantic::filter_to_categories(panel, side))
        }
        ActuationCmd::ResultTab { side, index } => match ui_tree::result_move_tab(side, index) {
            Ok(true) => Outcome::Changed,
            Ok(false) => Outcome::Unchanged,
            Err(why) => {
                if touch_input::log_input() && !touch_input::redacted() {
                    log_info!("TouchControls: ResultTab dropped ({:?})", why);
                }
                Outcome::Dropped
            }
        },
        ActuationCmd::LanguageStep { target } => match ui_tree::language_jump(target) {
            Ok(true) => Outcome::Changed,
            Ok(false) => Outcome::Unchanged,
            Err(why) => {
                if touch_input::log_input() {
                    log_info!("TouchControls: LanguageStep dropped ({:?})", why);
                }
                Outcome::Dropped
            }
        },
        ActuationCmd::NameKey { actor, side, key } => {
            eam_outcome(semantic::type_name_key(actor, side, key))
        }
        ActuationCmd::RegionFocus { actor, side, index } => {
            eam_outcome(ui_tree::region_focus(actor, side, index))
        }
        ActuationCmd::PaymentCursor { window, target } => {
            let plan = |cur: i32, target: i32, selectable: &[bool]| {
                payment_logic::plan_cursor(cur, target, selectable).map(|p| (p.up, p.count))
            };
            match ui_tree::payment_jump(window, target, plan) {
                Ok(true) => Outcome::Changed,
                Ok(false) => Outcome::Unchanged,
                Err(why) => {
                    if touch_input::log_input() {
                        log_info!("TouchControls: PaymentCursor dropped ({:?})", why);
                    }
                    Outcome::Dropped
                }
            }
        }
        ActuationCmd::OptionTabJump {
            tab,
            side,
            target,
            walk,
        } => {
            let target_i = i32::try_from(target).unwrap_or(-1);
            match ui_tree::option_tab_jump(tab, target_i, options_logic::cursor_jump_steps) {
                Ok(true) => Outcome::Changed,
                Ok(false) => Outcome::Unchanged,
                Err(why) => {
                    if touch_input::log_input() && !touch_input::redacted() {
                        log_info!(
                            "TouchControls: OptionTabJump refused ({:?}) -> walk {}",
                            why,
                            walk
                        );
                    }
                    done(request_walk(side, walk))
                }
            }
        }
        // Handled by `execute`.
        ActuationCmd::After { .. } => Outcome::Dropped,
    }
}

/// `steps` tab-cursor presses for `side` (+ = RIGHT); true when queued.
fn request_walk(side: usize, steps: i32) -> bool {
    let button = if steps > 0 {
        MenuButton::Right
    } else {
        MenuButton::Left
    };
    match steps.unsigned_abs() {
        0 => false,
        1 => input_manager::request_menu_pulse(side, button),
        n => input_manager::request_menu_steps(side, button, n),
    }
}

/// An entry-window action's outcome (the reason is traced without the
/// target, R41).
fn eam_outcome(r: Result<bool, ui_tree::EamReject>) -> Outcome {
    match r {
        Ok(true) => Outcome::Changed,
        Ok(false) => Outcome::Unchanged,
        Err(why) => {
            if touch_input::log_input() {
                log_info!("TouchControls: entry action dropped ({:?})", why);
            }
            Outcome::Dropped
        }
    }
}

/// Whether `within` is in the state a component key requires.
fn requirement_holds(within: NodeRef, require: KeyRequire) -> bool {
    match require {
        KeyRequire::None => true,
        KeyRequire::FilterFocus(category) => {
            ui_tree::filter_panel_ready(within) == Some(true)
                && ui_tree::filter_panel_category_focus(within) == Some(category)
        }
    }
}

fn trace_key_reject(why: &str) {
    if touch_input::log_input() && !touch_input::redacted() {
        log_info!("TouchControls: ComponentKey dropped ({})", why);
    }
}

fn trace(cmd: &ActuationCmd, outcome: Outcome) {
    if !touch_input::log_input() {
        return;
    }
    if touch_input::redacted() {
        log_info!("TouchControls: actuation redacted -> {:?}", outcome);
        return;
    }
    match cmd {
        ActuationCmd::GridSelect { target } => log_info!(
            "TouchControls: actuation GridSelect [{}] -> {:?}",
            target.index,
            outcome
        ),
        ActuationCmd::ComponentKey { key, side, .. } => log_info!(
            "TouchControls: actuation ComponentKey {} P{} -> {:?}",
            key,
            side + 1,
            outcome
        ),
        ActuationCmd::FilterToCategories { side, .. } => log_info!(
            "TouchControls: actuation FilterToCategories P{} -> {:?}",
            side + 1,
            outcome
        ),
        ActuationCmd::CardScan { side, .. } => log_info!(
            "TouchControls: actuation CardScan P{} -> {:?}",
            side + 1,
            outcome
        ),
        ActuationCmd::NameKey { side, .. } => log_info!(
            "TouchControls: actuation NameKey P{} -> {:?}",
            side + 1,
            outcome
        ),
        ActuationCmd::RegionFocus { side, .. } => log_info!(
            "TouchControls: actuation RegionFocus P{} -> {:?}",
            side + 1,
            outcome
        ),
        ActuationCmd::After { id, when, .. } => log_info!(
            "TouchControls: actuation After(#{} {:?}) -> {:?}",
            id,
            when,
            outcome
        ),
        _ => log_info!("TouchControls: actuation {:?} -> {:?}", cmd, outcome),
    }
}

fn trace_reject(reason: ui_tree::SelectReject) {
    if touch_input::log_input() && !touch_input::redacted() {
        log_info!("TouchControls: GridSelect dropped ({:?})", reason);
    }
}
