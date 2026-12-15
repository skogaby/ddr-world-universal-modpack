//! The payment windows' decisions (design R67 / R81, E3; research C §5,
//! sweep F §1.3 G-P2-1).
//!
//! **The game** (`PaymentWindowActor`, one per side, opened over mode
//! select once a side decided): up to four items (`item01_usr` …
//! `item04_usr`, the type list on the window) and the "return" button
//! (`return_usr`). The cursor is the item index, `-1` = return, `-2` =
//! nothing yet (the window opens with it). In the select state
//! `payment_window_move_cursor(window, up|down)` steps it — up from item 0
//! is return, up from return the last item, down past the last item is
//! return, from nothing it starts at item 0 — and passes over items the
//! player can't pay for (the test `payment_slots_refresh` stores in each
//! slot's "selectable" flag); START buys or chooses the item (coin credit,
//! PASELI, a free mode) or, on return, backs out. The PASELI receipt state
//! closes on START (or its timer).
//!
//! **Touch (R81):** a tap on a selectable item moves the cursor there
//! ([`step`] / [`plan_cursor`] — the game's own step, so the skip rule
//! holds); a tap on the item the game's cursor already sits on buys it
//! (START) — the standard tap / tap-again rule with the money safeguard of
//! `focus.rs`: the commit counts only when the live cursor is on the item
//! as the tap arrives and its focus has settled, never as a START queued
//! behind a pending focus, so a too-fast double tap only focuses. Free
//! modes follow the same rule (the type list is the game's, so no item is
//! assumed free). Return commits by tap-again (the R44 rule, no money). A
//! tap on an unaffordable item does nothing. In the receipt state an
//! own-half tap is START for that side.
//!
//! Pure and `crate::`-free (`scripts/validate_touch_controls.sh`).

use super::select_taps::{inside, Rect};

/// Item slots a window has.
pub const ITEM_SLOTS: usize = 4;
/// Cursor values.
pub const CURSOR_RETURN: i32 = -1;
pub const CURSOR_NOTHING: i32 = -2;
/// The window layer's item and return clips.
pub const ITEM_CLIPS: [&str; ITEM_SLOTS] = ["item01_usr", "item02_usr", "item03_usr", "item04_usr"];
pub const ITEM_BASE_CLIPS: [&str; ITEM_SLOTS] = [
    "item01_usr/base_usr",
    "item02_usr/base_usr",
    "item03_usr/base_usr",
    "item04_usr/base_usr",
];
pub const RETURN_CLIP: &str = "return_usr";

/// The screen halves' boundary.
pub const HALF_X: f32 = 640.0;

/// A tappable element of one window.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Item {
    Return,
    Slot(usize),
}

impl Item {
    /// The cursor value selecting it.
    pub fn cursor(self) -> i32 {
        match self {
            Item::Return => CURSOR_RETURN,
            Item::Slot(i) => i32::try_from(i).unwrap_or(i32::MAX),
        }
    }
}

/// The window's phase.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// Not shown (state 0).
    Closed,
    /// The list takes the cursor and START.
    Select,
    /// The PASELI receipt (START closes).
    Receipt,
    /// Opening, closing, connecting: no input.
    Busy,
}

pub fn phase(state: u32, select_state: u32, receipt_state: u32) -> Phase {
    if state == 0 {
        Phase::Closed
    } else if state == select_state {
        Phase::Select
    } else if state == receipt_state {
        Phase::Receipt
    } else {
        Phase::Busy
    }
}

/// One `payment_window_move_cursor(window, up ? 3 : 4)` on the cursor
/// `cur` of a list whose items are `selectable` (see the module doc).
pub fn step(cur: i32, up: bool, selectable: &[bool]) -> i32 {
    let n = i32::try_from(selectable.len()).unwrap_or(0);
    if n == 0 {
        return CURSOR_RETURN;
    }
    let stops = |i: i32| usize::try_from(i).map_or(true, |i| selectable.get(i) != Some(&false));
    let mut idx = cur;
    if idx == CURSOR_NOTHING {
        idx = 0;
        if stops(idx) {
            return idx;
        }
    }
    // Every pass reaches return within n + 1 steps.
    for _ in 0..=n {
        idx = if up {
            match idx {
                CURSOR_RETURN => n - 1,
                0 => CURSOR_RETURN,
                i => i - 1,
            }
        } else if idx + 1 >= n {
            CURSOR_RETURN
        } else {
            idx + 1
        };
        if idx < 0 || stops(idx) {
            return idx;
        }
    }
    CURSOR_RETURN
}

/// How to reach a target with [`step`]s.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CursorPlan {
    pub up: bool,
    pub count: u32,
}

fn valid_cursor(c: i32, n: usize) -> bool {
    c == CURSOR_RETURN || c == CURSOR_NOTHING || usize::try_from(c).is_ok_and(|c| c < n)
}

/// The fewer steps from `cur` to `target` (down on a tie); `count` 0 when
/// already there; `None` when the target is not an item the game stops on
/// or the cursor is out of range.
pub fn plan_cursor(cur: i32, target: i32, selectable: &[bool]) -> Option<CursorPlan> {
    let n = selectable.len();
    if !valid_cursor(cur, n) || !valid_cursor(target, n) || target == CURSOR_NOTHING {
        return None;
    }
    if cur == target {
        return Some(CursorPlan {
            up: false,
            count: 0,
        });
    }
    let walk = |up: bool| -> Option<u32> {
        let mut c = cur;
        for k in 1..=(n as u32 + 2) {
            c = step(c, up, selectable);
            if c == target {
                return Some(k);
            }
        }
        None
    };
    match (walk(false), walk(true)) {
        (Some(d), Some(u)) if u < d => Some(CursorPlan { up: true, count: u }),
        (Some(d), _) => Some(CursorPlan {
            up: false,
            count: d,
        }),
        (None, Some(u)) => Some(CursorPlan { up: true, count: u }),
        (None, None) => None,
    }
}

/// What a tap on an element means.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemKind {
    /// Focus, tap again = START (no money).
    Return,
    /// Focus; tap again once the cursor is on it = START (R81).
    Money,
    /// The game passes over it: nothing.
    Unaffordable,
}

/// `None` = not an item of this list.
pub fn classify(item: Item, selectable: &[bool]) -> Option<ItemKind> {
    match item {
        Item::Return => Some(ItemKind::Return),
        Item::Slot(i) => match selectable.get(i)? {
            true => Some(ItemKind::Money),
            false => Some(ItemKind::Unaffordable),
        },
    }
}

/// Whether `item` is the window's current selection.
pub fn is_current(item: Item, cursor: i32) -> bool {
    item.cursor() == cursor
}

pub fn touch_half(x: f32) -> usize {
    usize::from(x >= HALF_X)
}

/// The side an own-half tap is START for in the receipt phase.
pub fn receipt_side(x: f32, phases: [Phase; 2], bot: [bool; 2]) -> Option<usize> {
    let side = touch_half(x);
    (phases.get(side) == Some(&Phase::Receipt) && bot.get(side) == Some(&false)).then_some(side)
}

/// The element under `(x, y)` (later targets drawn on top win).
pub fn hit(targets: &[(Item, Rect)], x: f32, y: f32) -> Option<(Item, Rect)> {
    targets
        .iter()
        .rev()
        .find(|(_, r)| inside(*r, x, y))
        .copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [bool; 4] = [true, true, true, true];

    #[test]
    fn step_follows_the_game_order() {
        // Down: 0 → 1 → 2 → 3 → return → 0.
        assert_eq!(step(0, false, &ALL), 1);
        assert_eq!(step(3, false, &ALL), CURSOR_RETURN);
        assert_eq!(step(CURSOR_RETURN, false, &ALL), 0);
        // Up: 0 → return → 3.
        assert_eq!(step(0, true, &ALL), CURSOR_RETURN);
        assert_eq!(step(CURSOR_RETURN, true, &ALL), 3);
        assert_eq!(step(2, true, &ALL), 1);
        // From nothing: item 0 either way when it is selectable.
        assert_eq!(step(CURSOR_NOTHING, false, &ALL), 0);
        assert_eq!(step(CURSOR_NOTHING, true, &ALL), 0);
    }

    #[test]
    fn step_passes_over_unaffordable_items() {
        let s = [true, false, false, true];
        assert_eq!(step(0, false, &s), 3);
        assert_eq!(step(3, true, &s), 0);
        // Item 0 unaffordable from nothing: on in the step's direction.
        let s = [false, true];
        assert_eq!(step(CURSOR_NOTHING, false, &s), 1);
        assert_eq!(step(CURSOR_NOTHING, true, &s), CURSOR_RETURN);
        // Nothing affordable: every step lands on return.
        let none = [false, false, false];
        assert_eq!(step(CURSOR_RETURN, false, &none), CURSOR_RETURN);
        assert_eq!(step(CURSOR_RETURN, true, &none), CURSOR_RETURN);
        assert_eq!(step(CURSOR_NOTHING, true, &[]), CURSOR_RETURN);
    }

    #[test]
    fn plan_takes_the_shorter_way() {
        assert_eq!(
            plan_cursor(0, 2, &ALL),
            Some(CursorPlan {
                up: false,
                count: 2
            })
        );
        assert_eq!(
            plan_cursor(0, 3, &ALL),
            Some(CursorPlan { up: true, count: 2 })
        );
        assert_eq!(
            plan_cursor(1, CURSOR_RETURN, &ALL),
            Some(CursorPlan { up: true, count: 2 })
        );
        assert_eq!(
            plan_cursor(2, 2, &ALL),
            Some(CursorPlan {
                up: false,
                count: 0
            })
        );
        // From nothing: the first step lands on item 0.
        assert_eq!(
            plan_cursor(CURSOR_NOTHING, 0, &ALL),
            Some(CursorPlan {
                up: false,
                count: 1
            })
        );
        assert_eq!(
            plan_cursor(CURSOR_NOTHING, CURSOR_RETURN, &ALL),
            Some(CursorPlan { up: true, count: 2 })
        );
    }

    #[test]
    fn plan_reproduces_the_game_steps_over_skips() {
        let s = [true, false, true, false];
        for cur in [CURSOR_NOTHING, CURSOR_RETURN, 0, 2] {
            for target in [CURSOR_RETURN, 0, 2] {
                let Some(p) = plan_cursor(cur, target, &s) else {
                    panic!("{} -> {} planned nothing", cur, target);
                };
                let mut c = cur;
                for _ in 0..p.count {
                    c = step(c, p.up, &s);
                }
                assert_eq!(c, target, "{} -> {} via {:?}", cur, target, p);
            }
        }
    }

    #[test]
    fn plan_refuses_unreachable_or_bad_targets() {
        let s = [true, false, true];
        assert_eq!(plan_cursor(0, 1, &s), None);
        assert_eq!(plan_cursor(0, 3, &s), None);
        assert_eq!(plan_cursor(0, CURSOR_NOTHING, &s), None);
        assert_eq!(plan_cursor(5, 0, &s), None);
        assert_eq!(plan_cursor(-3, 0, &s), None);
    }

    #[test]
    fn decision_table() {
        let s = [true, false];
        assert_eq!(classify(Item::Return, &s), Some(ItemKind::Return));
        assert_eq!(classify(Item::Slot(0), &s), Some(ItemKind::Money));
        assert_eq!(classify(Item::Slot(1), &s), Some(ItemKind::Unaffordable));
        assert_eq!(classify(Item::Slot(2), &s), None);
        assert!(is_current(Item::Return, CURSOR_RETURN));
        assert!(is_current(Item::Slot(1), 1));
        assert!(!is_current(Item::Slot(0), CURSOR_NOTHING));
    }

    #[test]
    fn phases() {
        assert_eq!(phase(0, 3, 7), Phase::Closed);
        assert_eq!(phase(3, 3, 7), Phase::Select);
        assert_eq!(phase(7, 3, 7), Phase::Receipt);
        for s in [1, 2, 4, 5, 6, 8, 11, 13] {
            assert_eq!(phase(s, 3, 7), Phase::Busy);
        }
    }

    use super::super::super::focus::MONEY_SETTLE_MS;
    use super::super::select_taps::{Dep, Plan, SelectTaps, TapInfo};

    /// One tap on `item` as `payment.rs` plans it: classified, `is_current`
    /// read from the live cursor, `queued` = the last focus not run yet.
    fn tap_item(
        t: &mut SelectTaps<Item>,
        item: Item,
        cursor: i32,
        sel: &[bool],
        down_ms: u64,
        now_ms: u64,
        queued: bool,
    ) -> Plan<Item> {
        let money = classify(item, sel) == Some(ItemKind::Money);
        let tap = TapInfo {
            down_ms,
            now_ms,
            side: Some(0),
        };
        let dep = move |_| {
            if queued {
                Dep::Queued
            } else {
                Dep::Ran { ok: true }
            }
        };
        t.plan_money(Some((item, is_current(item, cursor))), money, tap, dep)
    }

    #[test]
    fn a_fast_double_tap_focuses_but_does_not_buy() {
        let mut t = SelectTaps::new();
        let sel = [true, true];
        // Tap 1 on item 1 (cursor on nothing): focus, the jump queued.
        assert_eq!(
            tap_item(&mut t, Item::Slot(1), CURSOR_NOTHING, &sel, 0, 150, false),
            Plan::Focus(Item::Slot(1))
        );
        t.focused(Item::Slot(1), Some(1), 150);
        // Tap 2 while the jump is still queued: focus only.
        assert_eq!(
            tap_item(&mut t, Item::Slot(1), CURSOR_NOTHING, &sel, 200, 350, true),
            Plan::Focus(Item::Slot(1))
        );
        t.focused(Item::Slot(1), Some(2), 350);
        // Tap 2' after the jump ran (cursor there) but before it settled.
        assert_eq!(
            tap_item(&mut t, Item::Slot(1), 1, &sel, 300, 450, false),
            Plan::Focus(Item::Slot(1))
        );
    }

    #[test]
    fn a_slow_second_tap_buys_once() {
        let mut t = SelectTaps::new();
        let sel = [true, true];
        assert_eq!(
            tap_item(&mut t, Item::Slot(0), CURSOR_NOTHING, &sel, 0, 150, false),
            Plan::Focus(Item::Slot(0))
        );
        t.focused(Item::Slot(0), Some(1), 150);
        let late = 150 + MONEY_SETTLE_MS;
        assert_eq!(
            tap_item(&mut t, Item::Slot(0), 0, &sel, late, late + 150, false),
            Plan::Commit {
                item: Item::Slot(0),
                side: 0,
                behind: None
            }
        );
        // A third tap right after: the commit lockout.
        assert!(matches!(
            tap_item(
                &mut t,
                Item::Slot(0),
                0,
                &sel,
                late + 200,
                late + 350,
                false
            ),
            Plan::Ignore(_) | Plan::Focus(_)
        ));
        // Not the live cursor (moved by a button since): focus again.
        let mut u = SelectTaps::new();
        u.focused(Item::Slot(0), Some(1), 0);
        assert_eq!(
            tap_item(&mut u, Item::Slot(1), 0, &sel, 2000, 2150, false),
            Plan::Focus(Item::Slot(1))
        );
        // The item the cursor already sits on (by buttons): one tap buys.
        let mut v = SelectTaps::new();
        assert!(matches!(
            tap_item(&mut v, Item::Slot(1), 1, &sel, 0, 150, false),
            Plan::Commit { .. }
        ));
        // Return: the R44 rule — a double tap commits behind its focus.
        let mut w = SelectTaps::new();
        assert_eq!(
            tap_item(&mut w, Item::Return, 0, &sel, 0, 150, false),
            Plan::Focus(Item::Return)
        );
        w.focused(Item::Return, Some(4), 150);
        assert_eq!(
            tap_item(&mut w, Item::Return, 0, &sel, 200, 350, true),
            Plan::Commit {
                item: Item::Return,
                side: 0,
                behind: Some(4)
            }
        );
    }

    #[test]
    fn receipt_tap_is_for_the_own_half() {
        let p = [Phase::Receipt, Phase::Select];
        assert_eq!(receipt_side(100.0, p, [false, false]), Some(0));
        assert_eq!(receipt_side(900.0, p, [false, false]), None);
        assert_eq!(receipt_side(100.0, p, [true, false]), None);
        assert_eq!(
            receipt_side(700.0, [Phase::Closed, Phase::Receipt], [false, false]),
            Some(1)
        );
    }

    #[test]
    fn hit_later_wins() {
        let t = [
            (Item::Slot(0), (100.0, 100.0, 400.0, 160.0)),
            (Item::Return, (300.0, 150.0, 420.0, 200.0)),
        ];
        assert_eq!(hit(&t, 150.0, 120.0).map(|h| h.0), Some(Item::Slot(0)));
        assert_eq!(hit(&t, 350.0, 155.0).map(|h| h.0), Some(Item::Return));
        assert_eq!(hit(&t, 50.0, 120.0), None);
    }
}
