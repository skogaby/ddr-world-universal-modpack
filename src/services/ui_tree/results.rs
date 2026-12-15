//! The stage-result screen's state for touch controls (design R57, §4.7
//! results.rs; Step 15).
//!
//! [`result_screen`] reads the live `ResultSequence`: its state-machine
//! state, the derived tab-phase state and the two `result::WindowActor`s
//! (`window_actors[side]`). [`result_tabs`] reads one actor's tab bar: the
//! current tab index, the tab count (the tab-kind vector), the header
//! GridPanel (its own rect is the strip's visible window — headers outside
//! it are masked) with its `TabHeader`s, and the current tab (class and
//! rect, for the GraphTab body). [`result_move_tab`] jumps a side to a tab
//! through the game's own `result_window_move_side(&seq, side, step)` —
//! `result_window_actor_move_index` (index clamp, `find_nearest_valid` on
//! the header grid, refresh flag) plus the game's switch / error sound —
//! after re-validating the sequence, the tab phase and the actor.
//!
//! Every offset is derived (`SignatureStore::derive_result_screen`); a miss
//! leaves every call `None` and the results controller keeps v1's
//! behaviour. Game thread; panic-contained like the rest of `ui_tree`.

use std::sync::atomic::{AtomicBool, Ordering};

use crate::core::signatures::ResultScreenLayout;
use crate::log_warn;

use super::component::GameTree;
use super::{class_in, current_sequence, is_class, walk, with_tree, GridItem, ObjRef};
use super::{Rect, UiClass, CTX};

/// State-stack levels accepted (`StateLevels` holds five).
const MAX_LEVEL: usize = 8;
/// Tabs accepted per window (the game builds at most eight kinds).
const MAX_TABS: usize = 16;

static MOVE_PANIC_WARNED: AtomicBool = AtomicBool::new(false);

/// The live result screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResultScreen {
    pub seq: ObjRef,
    /// `ResultSequence` state-machine state.
    pub state: u32,
    /// This build's tab-phase state.
    pub tab_state: u32,
    /// `window_actors[side]` (validated `result::WindowActor`s; `None`
    /// before the tab bar is built or for a side without one).
    pub actors: [Option<ObjRef>; 2],
}

impl ResultScreen {
    pub fn in_tabs(&self) -> bool {
        self.state == self.tab_state
    }
}

/// One window's tab bar.
#[derive(Clone, Debug, PartialEq)]
pub struct ResultTabs {
    /// Current tab index.
    pub index: usize,
    /// Tabs in the window.
    pub count: usize,
    /// The header GridPanel's rect (the strip's visible window).
    pub strip: Option<Rect>,
    /// The headers (child `i` = tab `i`).
    pub headers: Vec<GridItem>,
    /// The current tab's class and rect.
    pub current: Option<(UiClass, Option<Rect>)>,
}

/// Bytes of a `result::WindowActor` the reader touches.
fn actor_len(l: &ResultScreenLayout) -> usize {
    l.tab_kinds.max(l.tabs).max(l.tab_index).max(l.tab_panel) + 0x18
}

fn layout() -> Option<ResultScreenLayout> {
    CTX.get()?.result
}

/// Whether the result-screen derivations resolved.
pub fn result_available() -> bool {
    layout().is_some()
}

fn read_screen(t: &mut GameTree, seq: ObjRef, l: &ResultScreenLayout) -> Option<ResultScreen> {
    let stack = seq.ptr() + l.state_stack;
    let cur = (t.read_i32(stack + l.state_cur)? as u32 & 0xFFFF) as usize;
    if cur >= MAX_LEVEL {
        return None;
    }
    let state = t.read_i32(stack + cur * 8)? as u32;
    if state >= l.state_count {
        return None;
    }
    let mut actors = [None; 2];
    for (side, slot) in actors.iter_mut().enumerate() {
        let p = t.read_usize(seq.ptr() + l.window_actors + side * 8)?;
        if p == 0 {
            continue;
        }
        if let Some((n, UiClass::ResultWindowActor)) = t.object(p, actor_len(l)) {
            *slot = Some(n);
        }
    }
    Some(ResultScreen {
        seq,
        state,
        tab_state: l.tab_state,
        actors,
    })
}

/// The live `ResultSequence`, its state and window actors (`None` off the
/// result screen or when the derivations missed). Game thread.
pub fn result_screen() -> Option<ResultScreen> {
    let l = layout()?;
    let seq = current_sequence()?;
    if !is_class(seq, UiClass::ResultSequence) {
        return None;
    }
    with_tree(|t| read_screen(t, seq, &l))
}

fn actor_ok(t: &mut GameTree, actor: ObjRef, l: &ResultScreenLayout) -> bool {
    t.object(actor.ptr(), actor_len(l))
        .is_some_and(|(n, c)| c == UiClass::ResultWindowActor && n == actor)
}

/// `(index, count)` of an actor's tabs.
fn tab_position(t: &mut GameTree, actor: ObjRef, l: &ResultScreenLayout) -> Option<(usize, usize)> {
    let index = usize::try_from(t.read_i32(actor.ptr() + l.tab_index)?).ok()?;
    let begin = t.read_usize(actor.ptr() + l.tab_kinds)?;
    let end = t.read_usize(actor.ptr() + l.tab_kinds + 8)?;
    let count = end.checked_sub(begin)? / 4;
    (count > 0 && count <= MAX_TABS && index < count).then_some((index, count))
}

/// One actor's tab bar (see [`ResultTabs`]). Game thread.
pub fn result_tabs(actor: ObjRef) -> Option<ResultTabs> {
    let l = layout()?;
    with_tree(|t| {
        if !actor_ok(t, actor, &l) {
            return None;
        }
        let (index, count) = tab_position(t, actor, &l)?;
        let panel_ptr = t.read_usize(actor.ptr() + l.tab_panel)?;
        let panel = t.component(panel_ptr)?;
        if t.class(panel) != UiClass::GridPanel {
            return None;
        }
        let ctx = t.ctx;
        let strip = walk::rect(t, panel);
        let n = walk::Tree::child_count(t, panel).min(MAX_TABS);
        let mut headers = Vec::with_capacity(n);
        for i in 0..n {
            let Some(node) = walk::Tree::child(t, panel, i) else {
                continue;
            };
            let Some(rect) = walk::rect(t, node) else {
                continue;
            };
            headers.push(GridItem {
                index: i,
                node,
                class: class_in(ctx, node),
                rect,
                visible: walk::Tree::visible(t, node),
                enabled: walk::Tree::enabled(t, node),
            });
        }
        let current = (|| {
            let begin = t.read_usize(actor.ptr() + l.tabs)?;
            let obj = t.read_usize(begin.checked_add(index.checked_mul(16)?)?)?;
            let node = t.component(obj)?;
            let class = t.class(node);
            Some((class, walk::rect(t, node)))
        })();
        Some(ResultTabs {
            index,
            count,
            strip,
            headers,
            current,
        })
    })
}

/// Why a tab jump did not run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabReject {
    Unavailable,
    /// Not on the result screen's tab phase any more.
    NotTabs,
    /// No window for that side.
    NoWindow,
    /// The target is not a tab of that window.
    BadTarget,
}

type MoveSideFn = unsafe extern "system" fn(*const usize, i32, i32) -> u8;

/// Jump `side`'s window to tab `target` with the game's own tab step
/// (`result_window_move_side`, one call with the whole delta). `Ok(true)`
/// when the index moved, `Ok(false)` when it already was there. Game
/// thread.
pub fn result_move_tab(side: usize, target: usize) -> Result<bool, TabReject> {
    let Some(l) = layout() else {
        return Err(TabReject::Unavailable);
    };
    let Some(seq) = current_sequence().filter(|s| is_class(*s, UiClass::ResultSequence)) else {
        return Err(TabReject::NotTabs);
    };
    let checked = with_tree(|t| {
        let screen = read_screen(t, seq, &l)?;
        Some((screen, screen.actors.get(side).copied().flatten()))
    });
    let Some((screen, actor)) = checked else {
        return Err(TabReject::NotTabs);
    };
    if !screen.in_tabs() {
        return Err(TabReject::NotTabs);
    }
    let Some(actor) = actor else {
        return Err(TabReject::NoWindow);
    };
    let position = with_tree(|t| {
        let pos = tab_position(t, actor, &l)?;
        // move_index hands the header grid to find_nearest_valid unchecked.
        let panel = t.read_usize(actor.ptr() + l.tab_panel)?;
        let panel = t.component(panel)?;
        (t.class(panel) == UiClass::GridPanel).then_some(pos)
    });
    let Some((index, count)) = position else {
        return Err(TabReject::NoWindow);
    };
    if target >= count {
        return Err(TabReject::BadTarget);
    }
    let delta = target as i64 - index as i64;
    if delta == 0 {
        return Ok(false);
    }
    let (Ok(step), Ok(player)) = (i32::try_from(delta), i32::try_from(side)) else {
        return Err(TabReject::BadTarget);
    };
    let holder: usize = seq.ptr();
    let r = std::panic::catch_unwind(|| {
        // SAFETY: `move_side` derived with its shape checked (its callee is
        // the verified move_index); the sequence re-validated as the live
        // ResultSequence in its tab phase and `window_actors[side]` as a
        // WindowActor just above; `holder` is the `ResultSequence**` the
        // game itself passes (a local holding the sequence pointer); game
        // thread, between the game's updates.
        unsafe {
            let f: MoveSideFn = std::mem::transmute(l.move_side);
            f(&holder, player, step)
        }
    });
    match r {
        Ok(moved) => Ok(moved != 0),
        Err(_) => {
            if !MOVE_PANIC_WARNED.swap(true, Ordering::Relaxed) {
                log_warn!("UiTree: panic contained in a result tab move");
            }
            Err(TabReject::Unavailable)
        }
    }
}
