//! The commit rule (R44, `focus.rs`) over one screen's tappable items, for
//! the screens whose focus is a single game selection applied in the same
//! frame (mode select's StylePanels, language select's languages).
//!
//! [`SelectTaps::plan`] turns a tap on an item (or on nothing) into
//! [`Plan::Focus`] — the controller queues the selection and reports it
//! with [`SelectTaps::focused`] — or [`Plan::Commit`] (START for a side,
//! queued behind a selection still in flight). A selection that failed
//! (stale target, refused) drops the pending focus. Commits of one side
//! are at least [`COMMIT_INTERVAL_MS`] apart, so a fast triple tap is one
//! START.
//!
//! Pure and `crate::`-free (`scripts/validate_touch_controls.sh`).

use super::super::focus::{FocusTracker, ItemTap, TapIntent};

/// Minimum time between two commits of one side.
pub const COMMIT_INTERVAL_MS: u64 = 500;

/// `(x0, y0, x1, y1)` on the 1280×720 canvas.
pub type Rect = (f32, f32, f32, f32);

pub fn inside(r: Rect, x: f32, y: f32) -> bool {
    x >= r.0 && x < r.2 && y >= r.1 && y < r.3
}

/// Where a queued command is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dep {
    Queued,
    Ran { ok: bool },
    Unknown,
}

/// One tap.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TapInfo {
    /// When its contact came down.
    pub down_ms: u64,
    /// When the tap is delivered.
    pub now_ms: u64,
    /// The side a commit would be for (`None` = nobody may commit).
    pub side: Option<usize>,
}

/// Why a tap does nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    NoItem,
    NoSide,
    CommitTooSoon,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plan<K> {
    Ignore(Why),
    /// Select `K` (then report it with [`SelectTaps::focused`]).
    Focus(K),
    /// START for `side`; `behind` = the queued selection to run after.
    Commit {
        item: K,
        side: usize,
        behind: Option<u32>,
    },
}

/// One screen's tap state.
#[derive(Clone, Copy, Debug)]
pub struct SelectTaps<K> {
    focus: FocusTracker<K>,
    pending_cmd: Option<u32>,
    last_commit_ms: [Option<u64>; 2],
}

impl<K: Copy + PartialEq> Default for SelectTaps<K> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K: Copy + PartialEq> SelectTaps<K> {
    pub const fn new() -> Self {
        Self {
            focus: FocusTracker::new(),
            pending_cmd: None,
            last_commit_ms: [None; 2],
        }
    }

    /// Plan a tap on `hit` (`(item, is the game's current selection)`).
    pub fn plan(
        &mut self,
        hit: Option<(K, bool)>,
        tap: TapInfo,
        dep: impl Fn(u32) -> Dep,
    ) -> Plan<K> {
        self.plan_money(hit, false, tap, dep)
    }

    /// As [`plan`](Self::plan); a `money` item commits only when the
    /// read says it is current while no focus command is still queued (the
    /// read is then the live cursor) — see `focus.rs` for its settle time —
    /// so its commit never runs behind a focus.
    pub fn plan_money(
        &mut self,
        hit: Option<(K, bool)>,
        money: bool,
        tap: TapInfo,
        dep: impl Fn(u32) -> Dep,
    ) -> Plan<K> {
        if self.pending_cmd.map(&dep) == Some(Dep::Ran { ok: false }) {
            self.forget();
        }
        let Some((item, is_current)) = hit else {
            return Plan::Ignore(Why::NoItem);
        };
        let pending_dep = self.pending_cmd.map(&dep);
        let queued = pending_dep == Some(Dep::Queued);
        let other_in_flight = queued && self.focus.pending() != Some(item);
        let live = if money { !queued } else { !other_in_flight };
        let intent = self.focus.on_tap(
            ItemTap {
                item,
                is_current: is_current && live,
                money,
                down_ms: tap.down_ms,
            },
            tap.now_ms,
        );
        if intent == TapIntent::Focus {
            return Plan::Focus(item);
        }
        let behind = match pending_dep {
            Some(Dep::Queued) => self.pending_cmd,
            _ => None,
        };
        self.pending_cmd = None;
        let Some(side) = tap.side.filter(|s| *s < 2) else {
            return Plan::Ignore(Why::NoSide);
        };
        let Some(last) = self.last_commit_ms.get_mut(side) else {
            return Plan::Ignore(Why::NoSide);
        };
        if last.is_some_and(|t| tap.now_ms.saturating_sub(t) < COMMIT_INTERVAL_MS) {
            return Plan::Ignore(Why::CommitTooSoon);
        }
        *last = Some(tap.now_ms);
        Plan::Commit { item, side, behind }
    }

    /// The controller queued the selection of `item` as command `id`
    /// (`None` = refused). Selections run in the frame they are queued, so
    /// the focus counts as applied now.
    pub fn focused(&mut self, item: K, id: Option<u32>, now_ms: u64) {
        match id {
            Some(id) => {
                self.focus.focus_applied(item, now_ms);
                self.pending_cmd = Some(id);
            }
            None => self.forget(),
        }
    }

    /// The item the last tap focused, while a tap on it still commits.
    pub fn pending(&self) -> Option<K> {
        self.focus.pending()
    }

    /// Drop the pending focus (the selection moved some other way). The
    /// commit lockout stays.
    pub fn forget(&mut self) {
        self.focus.clear();
        self.pending_cmd = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tap(down_ms: u64, now_ms: u64) -> TapInfo {
        TapInfo {
            down_ms,
            now_ms,
            side: Some(0),
        }
    }

    #[test]
    fn tap_focuses_and_tap_again_commits() {
        let mut t = SelectTaps::new();
        assert_eq!(
            t.plan(Some((2u8, false)), tap(0, 150), |_| Dep::Unknown),
            Plan::Focus(2)
        );
        t.focused(2, Some(7), 150);
        // Long after: the game's selection is the item now.
        assert_eq!(
            t.plan(Some((2, true)), tap(3000, 3150), |_| Dep::Ran { ok: true }),
            Plan::Commit {
                item: 2,
                side: 0,
                behind: None
            }
        );
    }

    #[test]
    fn tapping_the_current_item_commits_at_once() {
        let mut t = SelectTaps::new();
        assert_eq!(
            t.plan(Some((1u8, true)), tap(0, 150), |_| Dep::Unknown),
            Plan::Commit {
                item: 1,
                side: 0,
                behind: None
            }
        );
    }

    #[test]
    fn a_double_tap_commits_behind_a_queued_focus() {
        let mut t = SelectTaps::new();
        assert_eq!(
            t.plan(Some((3u8, false)), tap(0, 150), |_| Dep::Unknown),
            Plan::Focus(3)
        );
        t.focused(3, Some(9), 150);
        assert_eq!(
            t.plan(Some((3, false)), tap(200, 350), |_| Dep::Queued),
            Plan::Commit {
                item: 3,
                side: 0,
                behind: Some(9)
            }
        );
    }

    #[test]
    fn a_failed_selection_forgets_the_focus() {
        let mut t = SelectTaps::new();
        t.plan(Some((3u8, false)), tap(0, 150), |_| Dep::Unknown);
        t.focused(3, Some(9), 150);
        assert_eq!(
            t.plan(Some((3, false)), tap(200, 350), |_| Dep::Ran { ok: false }),
            Plan::Focus(3)
        );
    }

    #[test]
    fn a_refused_selection_is_no_focus() {
        let mut t = SelectTaps::new();
        t.plan(Some((3u8, false)), tap(0, 150), |_| Dep::Unknown);
        t.focused(3, None, 150);
        assert_eq!(t.pending(), None);
        assert_eq!(
            t.plan(Some((3, false)), tap(200, 350), |_| Dep::Unknown),
            Plan::Focus(3)
        );
    }

    #[test]
    fn current_does_not_commit_while_another_focus_is_in_flight() {
        let mut t = SelectTaps::new();
        t.plan(Some((1u8, false)), tap(0, 150), |_| Dep::Unknown);
        t.focused(1, Some(4), 150);
        // Item 2 still reads current (the selection of 1 not run yet).
        assert_eq!(
            t.plan(Some((2, true)), tap(200, 350), |_| Dep::Queued),
            Plan::Focus(2)
        );
    }

    #[test]
    fn no_side_no_commit_and_lockout_per_side() {
        let mut t = SelectTaps::new();
        let none = TapInfo {
            down_ms: 0,
            now_ms: 150,
            side: None,
        };
        assert_eq!(
            t.plan(Some((1u8, true)), none, |_| Dep::Unknown),
            Plan::Ignore(Why::NoSide)
        );
        assert!(matches!(
            t.plan(Some((1, true)), tap(200, 350), |_| Dep::Unknown),
            Plan::Commit { .. }
        ));
        assert_eq!(
            t.plan(Some((1, true)), tap(400, 600), |_| Dep::Unknown),
            Plan::Ignore(Why::CommitTooSoon)
        );
        let p2 = TapInfo {
            down_ms: 650,
            now_ms: 700,
            side: Some(1),
        };
        assert!(matches!(
            t.plan(Some((1, true)), p2, |_| Dep::Unknown),
            Plan::Commit { side: 1, .. }
        ));
        assert!(matches!(
            t.plan(Some((1, true)), tap(800, 900), |_| Dep::Unknown),
            Plan::Commit { .. }
        ));
    }

    #[test]
    fn a_money_item_commits_only_once_the_cursor_is_on_it() {
        use super::super::super::focus::MONEY_SETTLE_MS;
        let mut t = SelectTaps::new();
        assert_eq!(
            t.plan_money(Some((2u8, false)), true, tap(0, 150), |_| Dep::Unknown),
            Plan::Focus(2)
        );
        t.focused(2, Some(5), 150);
        // A fast second tap while the focus is still queued: focus only,
        // even if the stale read says current.
        assert_eq!(
            t.plan_money(Some((2, true)), true, tap(200, 350), |_| Dep::Queued),
            Plan::Focus(2)
        );
        t.focused(2, Some(6), 350);
        // The jump ran, the cursor is on it, but the tap came too soon.
        assert_eq!(
            t.plan_money(Some((2, true)), true, tap(400, 550), |_| Dep::Ran {
                ok: true
            }),
            Plan::Focus(2)
        );
        t.focused(2, Some(7), 550);
        // A deliberate tap after the settle time buys, never behind a focus.
        let late = 550 + MONEY_SETTLE_MS;
        assert_eq!(
            t.plan_money(Some((2, true)), true, tap(late, late + 150), |_| Dep::Ran {
                ok: true
            }),
            Plan::Commit {
                item: 2,
                side: 0,
                behind: None
            }
        );
        // The same item without money commits as usual.
        assert!(matches!(
            t.plan_money(Some((2, true)), false, tap(4000, 4150), |_| Dep::Unknown),
            Plan::Commit { item: 2, .. }
        ));
    }

    #[test]
    fn nothing_hit_is_ignored() {
        let mut t: SelectTaps<u8> = SelectTaps::new();
        assert_eq!(
            t.plan(None, tap(0, 150), |_| Dep::Unknown),
            Plan::Ignore(Why::NoItem)
        );
    }

    #[test]
    fn inside_is_half_open() {
        let r = (10.0, 20.0, 30.0, 40.0);
        assert!(inside(r, 10.0, 20.0));
        assert!(!inside(r, 30.0, 25.0));
        assert!(!inside(r, 15.0, 40.0));
    }
}
