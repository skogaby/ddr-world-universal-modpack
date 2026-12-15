//! The commit rule — tap = focus, tap the focused item = commit
//! (`mods::touch_controls`).
//!
//! Every controller with focusable items asks [`FocusTracker::on_tap`] what
//! a tap on an item means, so the rule is identical on every screen:
//!
//! - **Commit** when the item is the game's current selection, or when it
//!   is the item a previous tap focused and that focus is still being
//!   applied (its actions are queued — [`FocusTracker::is_in_flight`] — or
//!   it was applied less than [`PENDING_COMMIT_MS`] ago). A quick double-tap
//!   on an item is therefore always "this one, go"; the controller queues
//!   the commit behind a focus still in flight.
//! - **Focus** otherwise.
//! - A tap that began before the previous tap was delivered (i.e. inside its
//!   lift grace — a separate contact the flutter re-attach didn't absorb)
//!   never commits.
//! - A money item (payment, R81) commits only when it already is the game's
//!   live selection when the tap arrives — never through a pending focus —
//!   and, when this tracker focused it, the tap came down at least
//!   [`MONEY_SETTLE_MS`] after that focus was applied (the player saw the
//!   cursor land). A too-fast double tap therefore only focuses; a tap that
//!   comes too soon leaves the settle clock running.
//!
//! Times are milliseconds on one clock: `down_ms` is when the tap's contact
//! came down (as the router saw its `Down`), `now_ms` when the `Tap` is
//! delivered. The controller reports the focus taking effect with
//! [`FocusTracker::focus_applied`] (immediately, for a same-frame grid
//! selection) and calls [`FocusTracker::clear`] when it drops a focus.
//!
//! Pure and `crate::`-free; mounted by `scripts/validate_touch_controls.sh`.

/// How long after a tap's focus was applied a tap on the same item still
/// commits even if the game's selection says otherwise.
pub const PENDING_COMMIT_MS: u64 = 400;
/// How long after its focus was applied a money item's tap-again may buy
/// (the tap's contact must come down this much later).
pub const MONEY_SETTLE_MS: u64 = 300;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TapIntent {
    Focus,
    Commit,
}

/// One tap on a focusable item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ItemTap<K> {
    pub item: K,
    /// The item is the game's current selection.
    pub is_current: bool,
    /// Committing it spends money.
    pub money: bool,
    /// When the tap's contact came down.
    pub down_ms: u64,
}

#[derive(Clone, Copy, Debug)]
struct Pending<K> {
    item: K,
    /// `None` while the focus actions are still queued.
    applied_ms: Option<u64>,
}

/// Per-controller focus state (see the module doc).
#[derive(Clone, Copy, Debug)]
pub struct FocusTracker<K> {
    pending: Option<Pending<K>>,
    /// When the previous tap was delivered.
    last_tap_ms: Option<u64>,
}

impl<K: Copy + PartialEq> Default for FocusTracker<K> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K: Copy + PartialEq> FocusTracker<K> {
    pub const fn new() -> Self {
        Self {
            pending: None,
            last_tap_ms: None,
        }
    }

    /// What `tap`, delivered at `now_ms`, means.
    pub fn on_tap(&mut self, tap: ItemTap<K>, now_ms: u64) -> TapIntent {
        let deliberate = self.last_tap_ms.map_or(true, |prev| tap.down_ms >= prev);
        self.last_tap_ms = Some(now_ms);
        if tap.money {
            let own = self.pending.filter(|p| p.item == tap.item);
            let settled = own.map_or(true, |p| {
                p.applied_ms
                    .is_some_and(|at| tap.down_ms >= at.saturating_add(MONEY_SETTLE_MS))
            });
            if deliberate && tap.is_current && settled {
                self.pending = None;
                return TapIntent::Commit;
            }
            // On the item already but too soon: keep the settle clock.
            if tap.is_current && own.is_some_and(|p| p.applied_ms.is_some()) {
                return TapIntent::Focus;
            }
            self.pending = Some(Pending {
                item: tap.item,
                applied_ms: None,
            });
            return TapIntent::Focus;
        }
        let pending = self.pending.is_some_and(|p| {
            p.item == tap.item
                && p.applied_ms
                    .map_or(true, |at| now_ms < at.saturating_add(PENDING_COMMIT_MS))
        });
        if deliberate && (tap.is_current || pending) {
            self.pending = None;
            return TapIntent::Commit;
        }
        self.pending = Some(Pending {
            item: tap.item,
            applied_ms: None,
        });
        TapIntent::Focus
    }

    /// The focus on `item` took effect at `now_ms`.
    pub fn focus_applied(&mut self, item: K, now_ms: u64) {
        if let Some(p) = self.pending.as_mut() {
            if p.item == item && p.applied_ms.is_none() {
                p.applied_ms = Some(now_ms);
            }
        }
    }

    /// The item focused by the last tap, while it can still be committed.
    pub fn pending(&self) -> Option<K> {
        self.pending.map(|p| p.item)
    }

    /// The pending focus's actions are still queued.
    pub fn is_in_flight(&self) -> bool {
        self.pending.is_some_and(|p| p.applied_ms.is_none())
    }

    pub fn clear(&mut self) {
        self.pending = None;
        self.last_tap_ms = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tap(item: u32, is_current: bool, down_ms: u64) -> ItemTap<u32> {
        ItemTap {
            item,
            is_current,
            money: false,
            down_ms,
        }
    }

    #[test]
    fn tap_focuses_then_tap_again_commits() {
        let mut f = FocusTracker::new();
        assert_eq!(f.on_tap(tap(3, false, 0), 150), TapIntent::Focus);
        assert_eq!(f.pending(), Some(3));
        assert!(f.is_in_flight());
        f.focus_applied(3, 160);
        assert!(!f.is_in_flight());
        // Long after: the item is the game's current selection.
        assert_eq!(f.on_tap(tap(3, true, 2000), 2150), TapIntent::Commit);
        assert_eq!(f.pending(), None);
    }

    #[test]
    fn tapping_the_current_item_commits() {
        let mut f = FocusTracker::new();
        assert_eq!(f.on_tap(tap(5, true, 0), 150), TapIntent::Commit);
    }

    #[test]
    fn tapping_another_item_moves_the_focus() {
        let mut f = FocusTracker::new();
        assert_eq!(f.on_tap(tap(1, false, 0), 150), TapIntent::Focus);
        assert_eq!(f.on_tap(tap(2, false, 300), 450), TapIntent::Focus);
        assert_eq!(f.pending(), Some(2));
    }

    #[test]
    fn a_pending_focus_commits_while_in_flight() {
        // Paced steps still walking the cursor: the game's selection is not
        // the tapped item yet.
        let mut f = FocusTracker::new();
        assert_eq!(f.on_tap(tap(4, false, 0), 150), TapIntent::Focus);
        assert_eq!(f.on_tap(tap(4, false, 300), 450), TapIntent::Commit);
    }

    #[test]
    fn a_pending_focus_commits_within_400_ms_of_being_applied() {
        let mut f = FocusTracker::new();
        f.on_tap(tap(4, false, 0), 150);
        f.focus_applied(4, 200);
        assert_eq!(f.on_tap(tap(4, false, 300), 599), TapIntent::Commit);

        let mut f = FocusTracker::new();
        f.on_tap(tap(4, false, 0), 150);
        f.focus_applied(4, 200);
        assert_eq!(f.on_tap(tap(4, false, 300), 600), TapIntent::Focus);
    }

    #[test]
    fn a_double_tap_after_the_grace_commits_and_inside_it_does_not() {
        // The first tap is delivered at lift + grace = 150; the second tap
        // began after that: tap + START.
        let mut f = FocusTracker::new();
        f.on_tap(tap(4, false, 0), 150);
        f.focus_applied(4, 150);
        assert_eq!(f.on_tap(tap(4, true, 150), 380), TapIntent::Commit);
        // A second contact that began inside the first's grace is flutter,
        // not a deliberate second tap — even on the now-current item.
        let mut f = FocusTracker::new();
        f.on_tap(tap(4, false, 0), 150);
        f.focus_applied(4, 150);
        assert_eq!(f.on_tap(tap(4, true, 120), 290), TapIntent::Focus);
    }

    #[test]
    fn money_commits_only_on_the_live_current_item_after_it_settled() {
        let mut f = FocusTracker::new();
        let money = |is_current, down_ms| ItemTap {
            item: 9u32,
            is_current,
            money: true,
            down_ms,
        };
        // A pending focus (in flight or just applied) never buys.
        assert_eq!(f.on_tap(money(false, 0), 150), TapIntent::Focus);
        assert_eq!(f.on_tap(money(false, 200), 350), TapIntent::Focus);
        f.focus_applied(9, 360);
        // The cursor is there, but the tap came down too soon after.
        assert_eq!(
            f.on_tap(money(true, 360 + MONEY_SETTLE_MS - 1), 700),
            TapIntent::Focus
        );
        f.focus_applied(9, 700);
        // Settled: tap again buys.
        assert_eq!(
            f.on_tap(money(true, 700 + MONEY_SETTLE_MS), 1100),
            TapIntent::Commit
        );
        // Already the game's selection with no focus of ours: buys at once.
        let mut g = FocusTracker::new();
        assert_eq!(g.on_tap(money(true, 0), 150), TapIntent::Commit);
        // Not the live cursor: never, however late.
        let mut h = FocusTracker::new();
        h.on_tap(money(false, 0), 150);
        h.focus_applied(9, 150);
        assert_eq!(h.on_tap(money(false, 5000), 5150), TapIntent::Focus);
        // A non-deliberate second contact (inside the first's grace): no.
        let mut d = FocusTracker::new();
        assert_eq!(d.on_tap(money(true, 1000), 1150), TapIntent::Commit);
        d.on_tap(money(false, 2000), 2150);
        d.focus_applied(9, 2150);
        assert_eq!(d.on_tap(money(true, 2100), 2900), TapIntent::Focus);
    }

    #[test]
    fn clear_forgets_the_pending_focus() {
        let mut f = FocusTracker::new();
        f.on_tap(tap(4, false, 0), 150);
        f.clear();
        assert_eq!(f.pending(), None);
        assert_eq!(f.on_tap(tap(4, false, 300), 450), TapIntent::Focus);
    }

    #[test]
    fn a_stale_application_report_is_ignored() {
        let mut f = FocusTracker::new();
        f.on_tap(tap(1, false, 0), 150);
        f.on_tap(tap(2, false, 300), 450);
        f.focus_applied(1, 460);
        assert!(f.is_in_flight(), "item 2's focus is still in flight");
    }
}
