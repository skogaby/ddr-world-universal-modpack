//! The options overlay's tab cursor for touch controls (design R93, D51;
//! research `.agents/scratchpad/2026-12-14-touchscreen-research/
//! H_tabs_and_lane_cover.md` §A).
//!
//! An `OptionTab` (the first row of each form's grid) keeps its live tab in
//! a cursor (`OptionState<int>`, through the derived state field). LEFT /
//! RIGHT / START on the tab all call the game's `move_cursor(cursor,
//! steps)`, which walks |steps| enabled slots and writes only the index
//! and value; the tab's own next `onUpdate` sees the new item and runs its
//! change callbacks once — the modpack's hooked `tab_filter_fn` among them.
//! [`option_tab_jump`] makes that one call with the whole step count, so a
//! tab tap shows no intermediate tab; it never calls the filter itself.
//!
//! Cursor fields (every one read or written by `move_cursor`, checked in
//! its bytes by `SignatureStore::derive_option_tab_cursor`): index i32
//! `+0x00`, value i32 `+0x10`, locked byte `+0x18`, slots `+0x20` / `+0x28`
//! (stride 0x10; slot `+0` → item {enabled byte `+0`, value i32 `+4`}).
//!
//! Game thread (the executor runs between the game's updates, as
//! `find_nearest_valid`); panic-contained; every pointer probed.

use std::sync::atomic::{AtomicBool, Ordering};

use crate::core::signatures::OptionTabCursorLayout;
use crate::log_warn;

use super::component::GameTree;
use super::{with_tree, NodeRef, UiClass, CTX};

const CUR_INDEX: usize = 0x00;
const CUR_VALUE: usize = 0x10;
const CUR_LOCKED: usize = 0x18;
const CUR_SLOTS: usize = 0x20;
const CUR_SLOTS_END: usize = 0x28;
const SLOT_STRIDE: usize = 0x10;
const ITEM_ENABLED: usize = 0x00;
const ITEM_VALUE: usize = 0x04;
/// Slots a tab cursor may hold (six tabs on every build).
const MAX_SLOTS: usize = 16;

static PANIC_WARNED: AtomicBool = AtomicBool::new(false);

fn layout() -> Option<OptionTabCursorLayout> {
    CTX.get()?.option_tab
}

/// Whether direct tab jumps are available (else the controller walks).
pub fn option_tab_jump_available() -> bool {
    layout().is_some()
}

/// Why a jump did not land.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabJumpReject {
    Unavailable,
    /// The node is gone or no OptionTab.
    NotTab,
    /// The cursor is unreadable or out of shape.
    Unreadable,
    /// The cursor is locked (the game moves nothing either).
    Locked,
    /// No enabled slot holds the target.
    BadTarget,
    /// The call ran but the value is not the target.
    Missed,
}

/// One read of a tab's cursor.
struct Cursor {
    ptr: usize,
    index: usize,
    value: i32,
    locked: bool,
    slots: Vec<(bool, i32)>,
}

fn read_cursor(t: &mut GameTree, tab: NodeRef, l: &OptionTabCursorLayout) -> Option<Cursor> {
    if !t.revalidate(tab) || t.class(tab) != UiClass::OptionTab {
        return None;
    }
    let ptr = t.read_usize(tab.ptr() + l.state)?;
    if ptr == 0 || ptr % 8 != 0 {
        return None;
    }
    let begin = t.read_usize(ptr + CUR_SLOTS)?;
    let end = t.read_usize(ptr + CUR_SLOTS_END)?;
    let bytes = end.checked_sub(begin)?;
    if bytes % SLOT_STRIDE != 0 || bytes / SLOT_STRIDE > MAX_SLOTS {
        return None;
    }
    let mut slots = Vec::with_capacity(bytes / SLOT_STRIDE);
    for i in 0..bytes / SLOT_STRIDE {
        let item = t.read_usize(begin + i * SLOT_STRIDE)?;
        if item == 0 {
            return None;
        }
        slots.push((
            t.read_u8(item + ITEM_ENABLED)? != 0,
            t.read_i32(item + ITEM_VALUE)?,
        ));
    }
    Some(Cursor {
        ptr,
        index: usize::try_from(t.read_i32(ptr + CUR_INDEX)?).ok()?,
        value: t.read_i32(ptr + CUR_VALUE)?,
        locked: t.read_u8(ptr + CUR_LOCKED)? != 0,
        slots,
    })
}

type MoveFn = unsafe extern "system" fn(usize, i32);

/// Move `tab`'s cursor onto tab `target` with one `move_cursor` call of
/// `plan(index, slots, target)` steps. `Ok(true)` when it moved there,
/// `Ok(false)` when it already was there. The tab's own next update fires
/// its change callbacks (the tab filter). Game thread.
pub fn option_tab_jump(
    tab: NodeRef,
    target: i32,
    plan: impl Fn(usize, &[(bool, i32)], i32) -> Option<i32>,
) -> Result<bool, TabJumpReject> {
    let Some(l) = layout() else {
        return Err(TabJumpReject::Unavailable);
    };
    let read = || with_tree(|t| read_cursor(t, tab, &l));
    let Some(c) = read() else {
        return Err(TabJumpReject::NotTab);
    };
    if c.locked {
        return Err(TabJumpReject::Locked);
    }
    if c.index >= c.slots.len() {
        return Err(TabJumpReject::Unreadable);
    }
    let Some(steps) = plan(c.index, &c.slots, target) else {
        return Err(TabJumpReject::BadTarget);
    };
    if steps == 0 {
        return if c.value == target {
            Ok(false)
        } else {
            Err(TabJumpReject::Missed)
        };
    }
    let ptr = c.ptr;
    let r = std::panic::catch_unwind(|| {
        // SAFETY: `move_cursor(OptionState<int>*, int)` resolved by
        // signature and cross-checked (`derive_option_tab_cursor`: the
        // OptionTab's onUpdate → settle_cursor → this call, and every
        // cursor field it touches); the cursor was read through the live,
        // re-validated OptionTab just above, unlocked, with an enabled
        // target slot (so a wrapping walk terminates); game thread,
        // between the game's updates.
        unsafe {
            let mv: MoveFn = std::mem::transmute(l.move_fn);
            mv(ptr, steps);
        }
    });
    if r.is_err() {
        if !PANIC_WARNED.swap(true, Ordering::Relaxed) {
            log_warn!("UiTree: panic contained in an options tab jump");
        }
        return Err(TabJumpReject::Unavailable);
    }
    match read() {
        Some(c) if c.value == target => Ok(true),
        _ => Err(TabJumpReject::Missed),
    }
}
