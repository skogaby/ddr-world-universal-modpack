//! e-amusement entry for touch controls (design R60–R62, §4.8 `entry.rs`;
//! Step 18).
//!
//! [`eam_windows`] reads the live `EAmEntryRootSequence` (canonical scene
//! 19): its two `EAmEntryWindowActor`s are the elements of the root's
//! `entry_windows` vector, found by structure (a begin / end pair among the
//! root's first 0x600 bytes whose one or two elements are window actors).
//! Per window: its side (the actor's player), the current step id (the
//! scene-state stack's state — the ark entry-flow scene of the window's
//! pad), the step's sub-state (the step-state stack), its body layer
//! (`kbLayer`, a slot of the BM2D layer pool), the login-options card row
//! (only while `update_entryflow_eapass_wait` is in its options sub-state:
//! the actor's GridPanel, found by the bounded class scan, and its
//! `LoginCard` children — unlisted Components) and the sign-up / transfer
//! choice. [`agreement_focus`] reads the agreement's `btn_yes_no_usr` clip
//! frame against its `yes` / `no` labels — the test
//! `update_entryflow_agreement` itself makes before it takes START.
//!
//! Step 20 (R72 / R73): on the dancer-name step a window also carries its
//! keyboard cursor, sub-state class and window-active flag ([`NameState`]);
//! [`name_write_cursor`] moves the cursor for an instant key (the caller
//! then performs the game's relabel). On the region step it carries the
//! region cursor ([`RegionCursor`]); [`region_focus`] moves it through the
//! game's own `region_set_visible`, old region off, new on.
//!
//! Every offset and state number is derived
//! (`SignatureStore::derive_eam_entry`); a miss leaves [`eam_windows`]
//! empty. Game thread; panic-contained like the rest of `ui_tree`.

use std::ffi::CStr;

use std::sync::atomic::{AtomicBool, Ordering};

use crate::core::entry_steps;
use crate::core::signatures::EamEntryLayout;
use crate::log_warn;
use crate::services::bm2d_api;

use super::component::GameTree;
use super::walk::{self, Rect};
use super::{current_sequence, discover, is_class, with_tree, NodeRef, ObjRef, UiClass, CTX};

/// Bytes of the root sequence scanned for the windows vector.
const ROOT_SCAN: usize = 0x600;
/// Windows accepted (one per side).
const MAX_WINDOWS: usize = 2;
/// State-stack levels (`StateLevels` holds five).
const MAX_LEVEL: usize = 5;
/// Login cards read at most (the game builds three).
const MAX_CARDS: usize = 4;
/// The step whose options sub-state shows the login cards
/// (`core::entry_steps::ID_EAPASS_WAIT`).
const ID_EAPASS_WAIT: u32 = 1;
/// The sign-up / transfer step (`core::entry_steps::ID_NEW_PASS_SELECT`).
const ID_NEW_PASS_SELECT: u32 = 4;
/// The agreement's YES / NO clip and its labels.
pub const AGREEMENT_CLIP: &str = "btn_yes_no_usr";
const LABEL_YES: &CStr = c"yes";
const LABEL_NO: &CStr = c"no";
/// Keyboard cells (`update_entry_dancer_name`).
const NAME_KEYS: usize = 50;
/// Regions per page and the most the region list holds.
const REGIONS_PER_PAGE: i32 = 15;
const MAX_REGIONS: usize = 256;

/// One login card.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LoginCard {
    /// Child slot in the grid (0 guest, 1 cardless, 2 reader).
    pub index: usize,
    pub node: NodeRef,
    pub rect: Rect,
    /// The card's own enable flag (the cardless card is disabled unless
    /// the cabinet allows it).
    pub enabled: bool,
    pub visible: bool,
}

/// The login-options row.
#[derive(Clone, Debug, PartialEq)]
pub struct LoginRow {
    pub grid: NodeRef,
    pub cur: Option<usize>,
    pub cards: Vec<LoginCard>,
}

/// One entry window.
#[derive(Clone, Debug, PartialEq)]
pub struct EamWindow {
    pub actor: ObjRef,
    /// 0 = P1, 1 = P2.
    pub side: usize,
    /// The step id (ark entry-flow scene).
    pub step: u32,
    /// The step's sub-state.
    pub sub: u32,
    /// The step runs a function of its own on this build.
    pub live: bool,
    /// The body layer's id.
    pub body_layer: Option<u32>,
    /// The login step is in its options sub-state (the cards take input).
    pub in_login_options: bool,
    /// The login cards (options sub-state only).
    pub login: Option<LoginRow>,
    /// The sign-up / transfer choice (0 none, 1 sign up, 2 transfer) on
    /// that step.
    pub choice: Option<i32>,
    /// The dancer-name step's keyboard.
    pub name: Option<NameState>,
    /// The region step's cursor.
    pub region: Option<RegionCursor>,
}

/// The dancer-name step of one window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NameState {
    /// The keyboard cursor (`None` out of 0..50).
    pub cursor: Option<usize>,
    /// The keyboard sub-state (START types).
    pub keyboard: bool,
    /// The confirm window's sub-state (START accepts).
    pub confirm: bool,
    /// The window takes input (its view is active).
    pub active: bool,
}

/// The region step's cursor of one window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RegionCursor {
    pub index: i32,
    /// 0 regions, 1 / 2 the page arrows.
    pub row: i32,
    pub page: i32,
    pub count: i32,
    /// The step is in its cursor sub-state.
    pub choosing: bool,
}

/// What the build offers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EamFamily {
    /// The login-options card row (20260224+).
    pub login_cards: bool,
    /// The 20250805 login prompt (START = play as guest).
    pub login_legacy: bool,
}

fn layout() -> Option<EamEntryLayout> {
    CTX.get()?.eam
}

/// Whether the entry derivations resolved.
pub fn eam_available() -> bool {
    layout().is_some()
}

/// The build's login family (`None` when the derivations missed).
pub fn eam_family() -> Option<EamFamily> {
    let l = layout()?;
    Some(EamFamily {
        login_cards: l.login_options_state.is_some(),
        login_legacy: l.login_legacy,
    })
}

fn stack_state(t: &mut GameTree, stack: usize, cur_off: usize) -> Option<u32> {
    let cur = (t.read_i32(stack + cur_off)? as u32 & 0xFFFF) as usize;
    if cur >= MAX_LEVEL {
        return None;
    }
    t.read_i32(stack + cur * 8).map(|s| s as u32)
}

fn actor_len(l: &EamEntryLayout) -> usize {
    l.player
        .max(l.body_layer)
        .max(l.signup_choice.unwrap_or(0))
        .max(l.step_state + 0x30)
        .max(l.name.map_or(0, |n| n.cursor.max(n.view)))
        .max(l.region.map_or(0, |r| r.codes + 8))
        + 0x10
}

/// The root's window actors (vector elements, in order).
fn window_actors(t: &mut GameTree, root: ObjRef, l: &EamEntryLayout) -> Option<Vec<ObjRef>> {
    let len = actor_len(l);
    let mut off = 8;
    while off + 16 <= ROOT_SCAN {
        let (Some(begin), Some(end)) = (
            t.read_usize(root.ptr() + off),
            t.read_usize(root.ptr() + off + 8),
        ) else {
            return None;
        };
        off += 8;
        let n = end.wrapping_sub(begin);
        if begin == 0 || begin % 8 != 0 || end <= begin || n % 8 != 0 || n / 8 > MAX_WINDOWS {
            continue;
        }
        let mut actors = Vec::with_capacity(n / 8);
        for k in 0..n / 8 {
            let Some(p) = t.read_usize(begin + k * 8) else {
                break;
            };
            match t.object(p, len) {
                Some((a, UiClass::EAmEntryWindowActor)) => actors.push(a),
                _ => break,
            }
        }
        if actors.len() == n / 8 {
            return Some(actors);
        }
    }
    None
}

struct Raw {
    actor: ObjRef,
    side: usize,
    step: u32,
    sub: u32,
    layer_entry: usize,
    choice: Option<i32>,
    name: Option<NameState>,
    region: Option<RegionCursor>,
}

fn read_raw(t: &mut GameTree, actor: ObjRef, l: &EamEntryLayout) -> Option<Raw> {
    match t.object(actor.ptr(), actor_len(l)) {
        Some((a, UiClass::EAmEntryWindowActor)) if a == actor => {}
        _ => return None,
    }
    let side = usize::try_from(t.read_i32(actor.ptr() + l.player)?)
        .ok()
        .filter(|s| *s < 2)?;
    let step = stack_state(t, actor.ptr() + l.scene_state, l.state_cur)?;
    let sub = stack_state(t, actor.ptr() + l.step_state, l.state_cur)?;
    let layer_entry = t.read_usize(actor.ptr() + l.body_layer)?;
    let choice = match (step, l.signup_choice) {
        (ID_NEW_PASS_SELECT, Some(off)) => t.read_i32(actor.ptr() + off),
        _ => None,
    };
    let name = match l.name {
        Some(n) if step as usize == entry_steps::ID_DANCER_NAME => {
            let cursor = t
                .read_i32(actor.ptr() + n.cursor)
                .and_then(|c| usize::try_from(c).ok())
                .filter(|c| *c < NAME_KEYS);
            let active = t
                .read_usize(actor.ptr() + n.view)
                .filter(|v| *v != 0)
                .and_then(|v| t.read_i32(v + n.view_active))
                .is_some_and(|a| a != 0);
            Some(NameState {
                cursor,
                keyboard: sub == n.keyboard_state,
                confirm: sub == n.confirm_state,
                active,
            })
        }
        _ => None,
    };
    let region = match l.region {
        Some(r) if step as usize == entry_steps::ID_REGION => {
            let a = actor.ptr();
            let count = region_codes(t, a, r.codes).map(|(_, n)| n as i32);
            match (
                t.read_i32(a + r.index),
                t.read_i32(a + r.row),
                t.read_i32(a + r.page),
                count,
            ) {
                (Some(index), Some(row), Some(page), Some(count)) => Some(RegionCursor {
                    index,
                    row,
                    page,
                    count,
                    choosing: sub == r.cursor_state,
                }),
                _ => None,
            }
        }
        _ => None,
    };
    Some(Raw {
        actor,
        side,
        step,
        sub,
        layer_entry,
        choice,
        name,
        region,
    })
}

/// The region codes vector at `actor + off`: its begin and length.
fn region_codes(t: &mut GameTree, actor: usize, off: usize) -> Option<(usize, usize)> {
    let begin = t.read_usize(actor + off)?;
    let end = t.read_usize(actor + off + 8)?;
    let bytes = end.checked_sub(begin)?;
    if begin == 0 || begin % 4 != 0 || bytes % 4 != 0 || bytes / 4 > MAX_REGIONS {
        return None;
    }
    Some((begin, bytes / 4))
}

fn login_row(actor: ObjRef) -> Option<LoginRow> {
    let grids = discover(actor, UiClass::GridPanel);
    with_tree(|t| {
        for g in grids {
            let Some(grid) = t.component(g.ptr()) else {
                continue;
            };
            if grid != g {
                continue;
            }
            let n = walk::Tree::child_count(t, grid);
            if n == 0 || n > MAX_CARDS {
                continue;
            }
            let mut cards = Vec::with_capacity(n);
            for index in 0..n {
                let Some(node) = walk::Tree::child(t, grid, index) else {
                    continue;
                };
                let Some(rect) = walk::rect(t, node) else {
                    continue;
                };
                cards.push(LoginCard {
                    index,
                    node,
                    rect,
                    enabled: walk::Tree::enabled(t, node),
                    visible: walk::Tree::visible(t, node),
                });
            }
            return Some(LoginRow {
                grid,
                cur: t.grid_cur_index(grid),
                cards,
            });
        }
        None
    })
}

/// The live entry windows (empty off scene 19's sequence or when the
/// derivations missed). Game thread.
pub fn eam_windows() -> Vec<EamWindow> {
    let Some(l) = layout() else {
        return Vec::new();
    };
    let Some(root) = current_sequence() else {
        return Vec::new();
    };
    if !is_class(root, UiClass::EAmEntryRootSequence) {
        return Vec::new();
    }
    let raws = with_tree(|t| {
        let actors = window_actors(t, root, &l)?;
        Some(
            actors
                .into_iter()
                .filter_map(|a| read_raw(t, a, &l))
                .collect::<Vec<_>>(),
        )
    })
    .unwrap_or_default();
    raws.into_iter()
        .map(|r| {
            let in_login_options = r.step == ID_EAPASS_WAIT && Some(r.sub) == l.login_options_state;
            let login = in_login_options.then(|| login_row(r.actor)).flatten();
            EamWindow {
                actor: r.actor,
                side: r.side,
                step: r.step,
                sub: r.sub,
                live: usize::try_from(r.step)
                    .ok()
                    .filter(|s| *s < 128)
                    .is_some_and(|s| l.live & (1u128 << s) != 0),
                body_layer: bm2d_api::pool_entry_layer_id(r.layer_entry),
                in_login_options,
                login,
                choice: r.choice,
                name: r.name,
                region: r.region,
            }
        })
        .collect()
}

/// The agreement's focus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum YesNo {
    /// Nothing chosen yet (the clip is before its `yes` label).
    Neither,
    Yes,
    No,
}

/// The agreement's focus from `btn_yes_no_usr` under the window's body
/// layer: before `yes` = none, `[yes, no)` = YES, from `no` = NO — the
/// game's own START test (`None` when the clip or a label does not
/// resolve). Game thread.
pub fn agreement_focus(layer: u32) -> Option<YesNo> {
    std::panic::catch_unwind(|| {
        let mc = bm2d_api::layer_find_child(layer, AGREEMENT_CLIP)?;
        let cur = bm2d_api::mc_current_frame(mc)?;
        let yes = bm2d_api::mc_frame_by_label(mc, LABEL_YES)?;
        let no = bm2d_api::mc_frame_by_label(mc, LABEL_NO)?;
        if no <= yes {
            return None;
        }
        Some(if cur < yes {
            YesNo::Neither
        } else if cur < no {
            YesNo::Yes
        } else {
            YesNo::No
        })
    })
    .ok()
    .flatten()
}

/// Why an entry-window action did not run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EamReject {
    /// The derivation or the game routine is missing.
    Unavailable,
    /// The window is no longer in the state the action was planned for.
    Stale,
    /// The target is not on the keyboard / page.
    BadTarget,
    /// A write or the game call failed.
    Failed,
}

/// The cursor write and relabel can run (the key tables matched).
pub fn name_instant_available() -> bool {
    layout().and_then(|l| l.name).is_some_and(|n| n.tables_ok)
}

/// The game's region highlight routine resolved.
pub fn region_instant_available() -> bool {
    layout()
        .and_then(|l| l.region)
        .is_some_and(|r| r.set_visible.is_some())
}

/// Re-read `actor` as the window of `side` at step `step`.
fn revalidate(t: &mut GameTree, actor: ObjRef, side: usize, step: usize) -> Option<Raw> {
    let l = layout()?;
    let root = current_sequence()?;
    if !is_class(root, UiClass::EAmEntryRootSequence) {
        return None;
    }
    let raw = read_raw(t, actor, &l)?;
    (raw.side == side && raw.step as usize == step).then_some(raw)
}

/// Move `side`'s keyboard cursor to cell `key` (the instant key, R72): only
/// in the keyboard sub-state of an active window, the cursor read as the
/// game's. Returns the old cursor and the body layer for the relabel the
/// caller performs (the game's diff-driven relabel will not see this
/// move). Game thread, between the game's updates.
pub fn name_write_cursor(
    actor: ObjRef,
    side: usize,
    key: usize,
) -> Result<(usize, u32), EamReject> {
    let Some(n) = layout().and_then(|l| l.name).filter(|n| n.tables_ok) else {
        return Err(EamReject::Unavailable);
    };
    if key >= NAME_KEYS {
        return Err(EamReject::BadTarget);
    }
    with_tree(|t| {
        let Some(raw) = revalidate(t, actor, side, entry_steps::ID_DANCER_NAME) else {
            return Some(Err(EamReject::Stale));
        };
        let Some(state) = raw.name else {
            return Some(Err(EamReject::Stale));
        };
        let Some(old) = state.cursor.filter(|_| state.keyboard && state.active) else {
            return Some(Err(EamReject::Stale));
        };
        let Some(layer) = bm2d_api::pool_entry_layer_id(raw.layer_entry) else {
            return Some(Err(EamReject::Unavailable));
        };
        if old != key && !t.write_i32(actor.ptr() + n.cursor, key as i32) {
            return Some(Err(EamReject::Failed));
        }
        Some(Ok((old, layer)))
    })
    .unwrap_or(Err(EamReject::Unavailable))
}

/// `region_set_visible(RegionView*, index, code, loop)`.
type RegionSetVisible = unsafe extern "C" fn(*const usize, i32, i32, bool);

static FOCUS_PANIC_WARNED: AtomicBool = AtomicBool::new(false);

/// What [`region_focus`] re-validated: old index, old code, new code.
type FocusPlan = Option<(i32, i32, i32)>;

fn region_focus_plan(
    t: &mut GameTree,
    actor: ObjRef,
    side: usize,
    index: i32,
    l: &EamEntryLayout,
    codes_off: usize,
    index_off: usize,
) -> Result<FocusPlan, EamReject> {
    let raw = revalidate(t, actor, side, entry_steps::ID_REGION).ok_or(EamReject::Stale)?;
    let c = raw.region.ok_or(EamReject::Stale)?;
    if !c.choosing || c.row != 0 {
        return Err(EamReject::Stale);
    }
    let on_page = (c.count - c.page * REGIONS_PER_PAGE).clamp(0, REGIONS_PER_PAGE);
    if !(0..on_page).contains(&index) || !(0..REGIONS_PER_PAGE).contains(&c.index) {
        return Err(EamReject::BadTarget);
    }
    if c.index == index {
        return Ok(None);
    }
    // The body layer must be a live pool slot (the routine draws on it).
    let entry = t
        .read_usize(actor.ptr() + l.body_layer)
        .ok_or(EamReject::Stale)?;
    bm2d_api::pool_entry_layer_id(entry).ok_or(EamReject::Stale)?;
    let (begin, n) = region_codes(t, actor.ptr(), codes_off).ok_or(EamReject::Stale)?;
    let mut code_at = |i: i32| -> Option<i32> {
        let k = usize::try_from(c.page * REGIONS_PER_PAGE + i).ok()?;
        if k >= n {
            return None;
        }
        t.read_i32(begin + k * 4)
    };
    let old_code = code_at(c.index).ok_or(EamReject::Stale)?;
    let new_code = code_at(index).ok_or(EamReject::BadTarget)?;
    if !t.write_i32(actor.ptr() + index_off, index) {
        return Err(EamReject::Failed);
    }
    Ok(Some((c.index, old_code, new_code)))
}

/// Focus region `index` of `side`'s current page through the game's own
/// highlight (R73), exactly as its LEFT / RIGHT do: the index written,
/// then the old region relit `loop_off` and the new one `loop_on`. Only in
/// the cursor sub-state with the cursor on the regions row. `Ok(false)`
/// when it is focused already. Game thread, between the game's updates.
pub fn region_focus(actor: ObjRef, side: usize, index: i32) -> Result<bool, EamReject> {
    let Some(l) = layout() else {
        return Err(EamReject::Unavailable);
    };
    let Some(r) = l.region else {
        return Err(EamReject::Unavailable);
    };
    let Some(f) = r.set_visible else {
        return Err(EamReject::Unavailable);
    };
    let plan = with_tree(|t| {
        Some(region_focus_plan(
            t, actor, side, index, &l, r.codes, r.index,
        ))
    })
    .unwrap_or(Err(EamReject::Unavailable))?;
    let Some((old, old_code, new_code)) = plan else {
        return Ok(false);
    };
    let view: usize = actor.ptr();
    let ran = std::panic::catch_unwind(|| {
        // SAFETY: `region_set_visible` derived and verified (it reads the
        // RegionView's window, the window's codes vector and its body
        // layer, all re-validated just above); `view` is the RegionView
        // {window} the game builds on its stack; game thread, between the
        // game's updates — the two calls the game's own cursor move makes.
        unsafe {
            let set: RegionSetVisible = std::mem::transmute(f);
            set(&view, old, old_code, false);
            set(&view, index, new_code, true);
        }
    });
    if ran.is_err() {
        if !FOCUS_PANIC_WARNED.swap(true, Ordering::Relaxed) {
            log_warn!("UiTree: panic contained in a region focus");
        }
        return Err(EamReject::Failed);
    }
    Ok(true)
}
