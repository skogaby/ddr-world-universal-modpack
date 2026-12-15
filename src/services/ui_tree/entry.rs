//! Mode select and language select for touch controls (design R55 / R56,
//! §4.7 `mode_select.rs` / `language.rs`; Step 16).
//!
//! [`mode_screen`] reads the live `SelectStyleSequence`: whether its state
//! machine is in the input state (the case that polls
//! `player_side_entry_decide`; afterwards the payment windows are open and
//! touch stays off), the begun sides (`started[2]` of its side-entry
//! object) and the panel tree found by structure from the sequence's
//! fields (no offsets): the root GridPanel is the discovered GridPanel
//! whose children are GridPanels holding `StylePanel`s; its children are
//! the rows (0 = SOLO / DUO, 1 = battle), each with its current index,
//! enable flag (the battle row is enabled only while pairing allows it)
//! and panels.
//!
//! [`language_actor`] finds the `LanguageWindowActor` under the live
//! `PreEntrySequence` (bounded class scan); [`language_window`] reads its
//! state (choosing or not), selection and language count;
//! [`language_jump`] moves the selection to an item with the game's own
//! `lang_select_switch(actor, dir)` called |Δ| times in one frame (A6:
//! each step relights its clips and plays its own voice / sound), after
//! re-validating the actor, the choosing state and the index.
//!
//! Every offset and state number is derived
//! (`SignatureStore::derive_entry_select`); a miss leaves the group's calls
//! `None` / `Unavailable`. Game thread; panic-contained like the rest of
//! `ui_tree`.

use std::sync::atomic::{AtomicBool, Ordering};

use crate::core::signatures::{LanguageWindowLayout, ModeSelectLayout};
use crate::log_warn;

use super::component::GameTree;
use super::{class_in, UiClass, CTX};
use super::{current_sequence, discover, is_class, walk, with_tree, GridItem, ObjRef};

/// State-stack levels accepted (`StateLevels` holds five).
const MAX_LEVEL: usize = 8;
/// Rows / panels read at most.
const MAX_ROWS: usize = 4;
const MAX_PANELS: usize = 8;
/// Languages accepted (the window has three clips).
const MAX_LANGS: usize = 3;

static JUMP_PANIC_WARNED: AtomicBool = AtomicBool::new(false);

/// One row grid of mode select.
#[derive(Clone, Debug, PartialEq)]
pub struct ModeRow {
    pub grid: super::NodeRef,
    pub cur: Option<usize>,
    /// The row's own enable flag.
    pub enabled: bool,
    /// The row's StylePanels (child slot = `index`).
    pub panels: Vec<GridItem>,
}

/// The live mode-select screen.
#[derive(Clone, Debug, PartialEq)]
pub struct ModeScreen {
    pub seq: ObjRef,
    /// The sequence is in its input state (panels and START live).
    pub input: bool,
    /// `player_side_entry_decide`'s begun sides.
    pub started: [bool; 2],
    pub root: super::NodeRef,
    pub root_cur: Option<usize>,
    pub rows: Vec<ModeRow>,
}

fn mode_layout() -> Option<ModeSelectLayout> {
    CTX.get()?.mode
}

fn language_layout() -> Option<LanguageWindowLayout> {
    CTX.get()?.language
}

/// Whether the mode-select derivations resolved.
pub fn mode_select_available() -> bool {
    mode_layout().is_some()
}

/// Whether the instant language jump is available.
pub fn language_jump_available() -> bool {
    language_layout().is_some()
}

/// The current state of the `StateLevels` at `stack` (`None` when the
/// level or state is out of range).
pub(super) fn stack_state(
    t: &mut GameTree,
    stack: usize,
    cur_off: usize,
    count: u32,
) -> Option<u32> {
    let cur = (t.read_i32(stack + cur_off)? as u32 & 0xFFFF) as usize;
    if cur >= MAX_LEVEL {
        return None;
    }
    let state = t.read_i32(stack + cur * 8)? as u32;
    (state < count).then_some(state)
}

/// The live mode-select screen (`None` off scene 20's sequence, when the
/// derivations missed or the panel tree is not found). Game thread.
pub fn mode_screen() -> Option<ModeScreen> {
    let l = mode_layout()?;
    let seq = current_sequence()?;
    if !is_class(seq, UiClass::SelectStyleSequence) {
        return None;
    }
    let grids = discover(seq, UiClass::GridPanel);
    with_tree(|t| {
        let state = stack_state(t, seq.ptr() + l.state_stack, l.state_cur, l.state_count)?;
        let entry = seq.ptr() + l.side_entry + l.started;
        let started = [t.read_u8(entry)? != 0, t.read_u8(entry + 1)? != 0];
        let ctx = t.ctx;
        let mut found = None;
        for g in grids {
            if !t.revalidate(g) {
                continue;
            }
            let n = walk::Tree::child_count(t, g).min(MAX_ROWS);
            let mut rows = Vec::with_capacity(n);
            let mut has_panels = false;
            for i in 0..n {
                let Some(row) = walk::Tree::child(t, g, i) else {
                    rows.clear();
                    break;
                };
                if class_in(ctx, row) != UiClass::GridPanel {
                    rows.clear();
                    break;
                }
                let m = walk::Tree::child_count(t, row).min(MAX_PANELS);
                let mut panels = Vec::with_capacity(m);
                for j in 0..m {
                    let Some(node) = walk::Tree::child(t, row, j) else {
                        continue;
                    };
                    if class_in(ctx, node) != UiClass::StylePanel {
                        continue;
                    }
                    let Some(rect) = walk::rect(t, node) else {
                        continue;
                    };
                    panels.push(GridItem {
                        index: j,
                        node,
                        class: UiClass::StylePanel,
                        rect,
                        visible: walk::Tree::visible(t, node),
                        enabled: walk::Tree::enabled(t, node),
                    });
                }
                has_panels |= !panels.is_empty();
                rows.push(ModeRow {
                    grid: row,
                    cur: t.grid_cur_index(row),
                    enabled: walk::Tree::enabled(t, row),
                    panels,
                });
            }
            if has_panels && !rows.is_empty() {
                found = Some((g, rows));
                break;
            }
        }
        let (root, rows) = found?;
        Some(ModeScreen {
            seq,
            input: state == l.input_state,
            started,
            root,
            root_cur: t.grid_cur_index(root),
            rows,
        })
    })
}

/// The language window under the live `PreEntrySequence` (`None` off
/// language select). Needs only the class table. Game thread.
pub fn language_actor() -> Option<ObjRef> {
    let seq = current_sequence()?;
    if !is_class(seq, UiClass::PreEntrySequence) {
        return None;
    }
    discover(seq, UiClass::LanguageWindowActor)
        .into_iter()
        .next()
}

/// The language window's state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LanguageWindow {
    pub actor: ObjRef,
    /// In the choosing state (the game reads the pads).
    pub choosing: bool,
    /// The selection (`None` = none yet).
    pub sel: Option<usize>,
    /// Languages shown.
    pub count: usize,
}

fn actor_len(l: &LanguageWindowLayout) -> usize {
    l.items.max(l.index).max(l.state_stack + 0x30) + 0x10
}

fn read_window(
    t: &mut GameTree,
    actor: ObjRef,
    l: &LanguageWindowLayout,
) -> Option<LanguageWindow> {
    match t.object(actor.ptr(), actor_len(l)) {
        Some((n, UiClass::LanguageWindowActor)) if n == actor => {}
        _ => return None,
    }
    let state = stack_state(t, actor.ptr() + l.state_stack, l.state_cur, l.state_count)?;
    let begin = t.read_usize(actor.ptr() + l.items)?;
    let end = t.read_usize(actor.ptr() + l.items + 8)?;
    let count = end.checked_sub(begin)? / 4;
    if count > MAX_LANGS {
        return None;
    }
    let sel = usize::try_from(t.read_i32(actor.ptr() + l.index)?)
        .ok()
        .filter(|s| *s < count);
    Some(LanguageWindow {
        actor,
        choosing: state == l.choosing_state,
        sel,
        count,
    })
}

/// The live language window's state (`None` off language select or when
/// the derivations missed). Game thread.
pub fn language_window() -> Option<LanguageWindow> {
    let l = language_layout()?;
    let actor = language_actor()?;
    with_tree(|t| read_window(t, actor, &l))
}

/// Why a language jump did not run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LangReject {
    Unavailable,
    /// No window, or not in its choosing state.
    NotChoosing,
    /// No selection yet, or the target is not a shown language.
    BadTarget,
}

type SwitchFn = unsafe extern "system" fn(usize, i32);
/// `lang_select_switch` directions (the game's menu codes LEFT / RIGHT).
const DIR_BACK: i32 = 1;
const DIR_FORWARD: i32 = 2;

/// Move the language selection to item `target` with the game's own
/// `lang_select_switch`, |Δ| calls in this frame. `Ok(true)` when it
/// moved, `Ok(false)` when it already was there. Game thread.
pub fn language_jump(target: usize) -> Result<bool, LangReject> {
    let Some(l) = language_layout() else {
        return Err(LangReject::Unavailable);
    };
    let Some(actor) = language_actor() else {
        return Err(LangReject::NotChoosing);
    };
    let Some(w) = with_tree(|t| read_window(t, actor, &l)) else {
        return Err(LangReject::NotChoosing);
    };
    if !w.choosing {
        return Err(LangReject::NotChoosing);
    }
    let Some(sel) = w.sel else {
        return Err(LangReject::BadTarget);
    };
    if target >= w.count {
        return Err(LangReject::BadTarget);
    }
    if target == sel {
        return Ok(false);
    }
    let dir = if target > sel { DIR_FORWARD } else { DIR_BACK };
    let steps = sel.abs_diff(target);
    let r = std::panic::catch_unwind(|| {
        for _ in 0..steps {
            // SAFETY: `lang_select_switch(LanguageWindowActor*, int)`
            // resolved by signature with its field reads checked; the actor
            // re-validated (vtable, choosing state, items, index) just
            // above; each call clamps the index itself; game thread,
            // between the game's updates.
            unsafe {
                let f: SwitchFn = std::mem::transmute(l.switch_fn);
                f(actor.ptr(), dir);
            }
        }
    });
    if r.is_err() {
        if !JUMP_PANIC_WARNED.swap(true, Ordering::Relaxed) {
            log_warn!("UiTree: panic contained in a language jump");
        }
        return Err(LangReject::Unavailable);
    }
    let after = with_tree(|t| read_window(t, actor, &l)).and_then(|w| w.sel);
    Ok(after != Some(sel))
}
