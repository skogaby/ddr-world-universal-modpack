//! The region select (design R73 / D38, superseding R65's walk; sweep F
//! §4.2): a model of the game's region cursor and the plans for a tap, a
//! page arrow and a page swipe.
//!
//! **The game** (`eam_entry_window_actor_update_select_region`, 0x9f8d0
//! @20260915, its cursor state): the window's regions are paged 15 to a
//! page in rows of three (`region01_usr`…`region15_usr`, the last page
//! partly filled); the cursor is the region index on the page, a row (0 =
//! the regions, 1 = the left "previous page" arrow `page_l_usr`, 2 = the
//! right "next page" arrow `page_r_usr`) and the page. `rep` moves the
//! cursor ([`apply`]); START on a region takes it, START on an arrow turns
//! the page ([`apply_start`]) and leaves the arrow lit. A page turn is only
//! reachable through START on an arrow row.
//!
//! **Touch:**
//! - tap a region = instant focus through the game's own highlight routine
//!   (`region_set_visible`: old off, new on, the index written as the game
//!   writes it) while the cursor is on the regions ([`plan_tap`]); tap the
//!   focused region = START (confirm);
//! - tap a page arrow / swipe (left = next page, right = previous) = a paced
//!   walk to that arrow's row, START, then UP back to the regions (the
//!   game's paging is not callable without its stack-built view);
//! - fallback without the routine (or with an arrow lit): the paced walk.
//!
//! Pure and `crate::`-free (`scripts/validate_touch_controls.sh`).

use std::collections::VecDeque;

/// Regions per page.
pub const PER_PAGE: i32 = 15;
/// Regions per row.
pub const COLS: i32 = 3;
/// Cursor rows.
pub const ROW_REGIONS: i32 = 0;
pub const ROW_PREV: i32 = 1;
pub const ROW_NEXT: i32 = 2;
/// The page arrows' clips.
pub const PREV_CLIP: &str = "page_l_usr";
pub const NEXT_CLIP: &str = "page_r_usr";

/// The region `i`'s clip on the page (0-based).
pub fn region_clip(i: usize) -> String {
    format!("region{:02}_usr", i + 1)
}

/// The game's region cursor.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RegionState {
    /// The region index on the page (0..15).
    pub index: i32,
    /// 0 regions, 1 previous-page arrow, 2 next-page arrow.
    pub row: i32,
    pub page: i32,
    /// Regions in the list.
    pub count: i32,
}

impl RegionState {
    pub fn pages(&self) -> i32 {
        self.count / PER_PAGE + i32::from(self.count % PER_PAGE != 0)
    }

    /// Regions on the current page.
    pub fn on_page(&self) -> i32 {
        (self.count - self.page * PER_PAGE).clamp(0, PER_PAGE)
    }

    /// Whether the state is one the game can be in.
    pub fn valid(&self) -> bool {
        self.count > 0
            && (0..self.pages()).contains(&self.page)
            && (0..PER_PAGE).contains(&self.index)
            && (ROW_REGIONS..=ROW_NEXT).contains(&self.row)
    }
}

/// A pad press.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Press {
    Left,
    Right,
    Up,
    Down,
    Start,
}

const MOVES: [Press; 4] = [Press::Left, Press::Right, Press::Up, Press::Down];

/// The game's cursor move for one `rep` press (START excluded).
pub fn apply(s: RegionState, p: Press) -> RegionState {
    let mut n = s;
    let pages = s.pages();
    match s.row {
        ROW_NEXT => match p {
            Press::Left if s.page > 0 => n.row = ROW_PREV,
            Press::Up => n.row = ROW_REGIONS,
            _ => {}
        },
        ROW_PREV => match p {
            Press::Right if s.page + 1 < pages => n.row = ROW_NEXT,
            Press::Up => n.row = ROW_REGIONS,
            _ => {}
        },
        _ => {
            let old = s.index;
            let mut next = s.index;
            match p {
                Press::Left => next -= 1,
                Press::Right => {
                    if old == PER_PAGE - 1 || s.page * PER_PAGE + old == s.count - 1 {
                        return s;
                    }
                    next += 1;
                }
                Press::Up => next -= COLS,
                Press::Down => {
                    let col = old % COLS;
                    let row = old / COLS + 1;
                    let rows = (s.on_page() - 1) / COLS + 1;
                    if rows > row && s.count > s.index + s.page * PER_PAGE + COLS {
                        next += COLS;
                    } else {
                        let to_row = if s.page > 0 || pages > s.page + 1 {
                            if s.page <= 0 {
                                ROW_NEXT
                            } else if pages > s.page + 1 {
                                if col > 1 {
                                    ROW_NEXT
                                } else {
                                    ROW_PREV
                                }
                            } else {
                                ROW_PREV
                            }
                        } else {
                            ROW_REGIONS
                        };
                        if to_row != ROW_REGIONS {
                            n.row = to_row;
                            return n;
                        }
                    }
                }
                Press::Start => {}
            }
            n.index = next.clamp(0, PER_PAGE - 1);
        }
    }
    n
}

/// START on an arrow row: the page turn (the index fixed up as the game
/// does). `None` on the regions row (START takes the region there).
pub fn apply_start(s: RegionState) -> Option<RegionState> {
    let mut n = s;
    match s.row {
        ROW_PREV => {
            n.page = (s.page - 1).max(0);
            if n.page != s.page {
                let last = (s.count - n.page * PER_PAGE).min(PER_PAGE - 1);
                if last > s.index && last / COLS > s.index / COLS {
                    n.index = last;
                }
            }
            Some(n)
        }
        ROW_NEXT => {
            n.page = (s.page + 1).min(s.pages() - 1);
            if n.page != s.page {
                let first = n.page * PER_PAGE;
                if s.index + first >= s.count {
                    n.index = s.count - 1 - first;
                }
            }
            Some(n)
        }
        _ => None,
    }
}

/// Runs of one press: `(press, count)`.
pub type Presses = Vec<(Press, u32)>;

fn push(runs: &mut Presses, p: Press) {
    match runs.last_mut() {
        Some((last, n)) if *last == p => *n += 1,
        _ => runs.push((p, 1)),
    }
}

/// The shortest move sequence from `s` to a state `goal` accepts (moves
/// never change the page).
fn bfs(s: RegionState, goal: impl Fn(&RegionState) -> bool) -> Option<Presses> {
    if !s.valid() {
        return None;
    }
    let mut seen: Vec<RegionState> = vec![s];
    let mut prev: Vec<(RegionState, RegionState, Press)> = Vec::new();
    let mut queue = VecDeque::from([s]);
    let mut end = None;
    while let Some(c) = queue.pop_front() {
        if goal(&c) {
            end = Some(c);
            break;
        }
        for p in MOVES {
            let n = apply(c, p);
            if !seen.contains(&n) {
                seen.push(n);
                prev.push((n, c, p));
                queue.push_back(n);
            }
        }
    }
    let mut c = end?;
    let mut moves = Vec::new();
    while c != s {
        let (_, from, p) = *prev.iter().find(|(n, _, _)| *n == c)?;
        moves.push(p);
        c = from;
    }
    moves.reverse();
    let mut runs = Vec::new();
    for p in moves {
        push(&mut runs, p);
    }
    Some(runs)
}

/// The presses that focus region `index` on the current page.
pub fn focus_walk(s: RegionState, index: i32) -> Option<Presses> {
    if !(0..s.on_page()).contains(&index) {
        return None;
    }
    bfs(s, |c| c.row == ROW_REGIONS && c.index == index)
}

/// A page direction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageDir {
    Prev,
    Next,
}

/// The presses that turn the page: walk to the arrow's row, START, then UP
/// back to the regions. `None` when there is no such page.
pub fn page_walk(s: RegionState, dir: PageDir) -> Option<Presses> {
    let (row, ok) = match dir {
        PageDir::Prev => (ROW_PREV, s.page > 0),
        PageDir::Next => (ROW_NEXT, s.page + 1 < s.pages()),
    };
    if !ok {
        return None;
    }
    let mut runs = bfs(s, |c| c.row == row)?;
    push(&mut runs, Press::Start);
    push(&mut runs, Press::Up);
    Some(runs)
}

/// What a tap hit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Nothing,
    /// A region on the page (0-based).
    Region(i32),
    Arrow(PageDir),
}

/// What a touch does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RegionPlan {
    /// Focus `index` through the game's highlight routine.
    Instant {
        index: i32,
    },
    /// START (confirm the focused region).
    Start,
    /// Paced presses.
    Presses(Presses),
    Ignore,
}

/// The plan for a tap on `target` (`instant` = the game's highlight routine
/// is available).
pub fn plan_tap(s: RegionState, target: Target, instant: bool) -> RegionPlan {
    if !s.valid() {
        return RegionPlan::Ignore;
    }
    match target {
        Target::Region(i) if (0..s.on_page()).contains(&i) => {
            if s.row == ROW_REGIONS && s.index == i {
                RegionPlan::Start
            } else if instant && s.row == ROW_REGIONS {
                RegionPlan::Instant { index: i }
            } else {
                match focus_walk(s, i) {
                    Some(p) => RegionPlan::Presses(p),
                    None => RegionPlan::Ignore,
                }
            }
        }
        Target::Arrow(dir) => plan_page(s, dir),
        _ => RegionPlan::Ignore,
    }
}

/// The plan for a page turn (an arrow tap or a horizontal swipe).
pub fn plan_page(s: RegionState, dir: PageDir) -> RegionPlan {
    if !s.valid() {
        return RegionPlan::Ignore;
    }
    match page_walk(s, dir) {
        Some(p) => RegionPlan::Presses(p),
        None => RegionPlan::Ignore,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn st(index: i32, row: i32, page: i32, count: i32) -> RegionState {
        RegionState {
            index,
            row,
            page,
            count,
        }
    }

    fn replay(mut s: RegionState, p: &Presses) -> RegionState {
        for (press, n) in p {
            for _ in 0..*n {
                s = match press {
                    Press::Start => apply_start(s).expect("arrow row"),
                    m => apply(s, *m),
                };
            }
        }
        s
    }

    #[test]
    fn pages_and_partial_last_page() {
        let s = st(0, 0, 0, 47);
        assert_eq!(s.pages(), 4);
        assert_eq!(s.on_page(), 15);
        assert_eq!(st(0, 0, 3, 47).on_page(), 2);
        assert_eq!(st(0, 0, 0, 15).pages(), 1);
        assert!(!st(0, 0, 4, 47).valid());
        assert!(!st(15, 0, 0, 47).valid());
        assert!(!st(0, 0, 0, 0).valid());
        assert_eq!(region_clip(0), "region01_usr");
        assert_eq!(region_clip(14), "region15_usr");
    }

    #[test]
    fn moves_mirror_the_game() {
        // Left / right within a page, clamped, not wrapping to a page.
        assert_eq!(apply(st(0, 0, 0, 47), Press::Left).index, 0);
        assert_eq!(apply(st(4, 0, 0, 47), Press::Right).index, 5);
        assert_eq!(apply(st(14, 0, 0, 47), Press::Right).index, 14);
        // The last region of the list stops RIGHT.
        assert_eq!(apply(st(1, 0, 3, 47), Press::Right).index, 1);
        // UP clamps to 0 from the top row (the game's clamp).
        assert_eq!(apply(st(2, 0, 0, 47), Press::Up).index, 0);
        assert_eq!(apply(st(7, 0, 0, 47), Press::Up).index, 4);
        // DOWN within the page.
        assert_eq!(apply(st(7, 0, 0, 47), Press::Down).index, 10);
        // DOWN from the bottom row: first page → next arrow.
        assert_eq!(apply(st(13, 0, 0, 47), Press::Down).row, ROW_NEXT);
        // A middle page: column 2 → next arrow, columns 0-1 → previous.
        assert_eq!(apply(st(14, 0, 1, 47), Press::Down).row, ROW_NEXT);
        assert_eq!(apply(st(12, 0, 1, 47), Press::Down).row, ROW_PREV);
        // The last page → previous arrow.
        assert_eq!(apply(st(0, 0, 3, 47), Press::Down).row, ROW_PREV);
        // A single page: DOWN on the bottom row does nothing.
        assert_eq!(apply(st(13, 0, 0, 15), Press::Down), st(13, 0, 0, 15));
        // A partly filled row: DOWN into an empty cell goes to the arrow.
        assert_eq!(apply(st(1, 0, 3, 47), Press::Down).row, ROW_PREV);
        // Arrow rows.
        assert_eq!(apply(st(5, ROW_NEXT, 1, 47), Press::Left).row, ROW_PREV);
        assert_eq!(apply(st(5, ROW_NEXT, 0, 47), Press::Left).row, ROW_NEXT);
        assert_eq!(apply(st(5, ROW_PREV, 1, 47), Press::Right).row, ROW_NEXT);
        assert_eq!(apply(st(5, ROW_PREV, 3, 47), Press::Right).row, ROW_PREV);
        assert_eq!(apply(st(5, ROW_PREV, 3, 47), Press::Up), st(5, 0, 3, 47));
    }

    #[test]
    fn start_turns_pages_like_the_game() {
        assert_eq!(apply_start(st(3, 0, 0, 47)), None);
        // Next page keeps the index unless the new page is shorter.
        assert_eq!(
            apply_start(st(13, ROW_NEXT, 0, 47)),
            Some(st(13, ROW_NEXT, 1, 47))
        );
        assert_eq!(
            apply_start(st(13, ROW_NEXT, 2, 47)),
            Some(st(1, ROW_NEXT, 3, 47))
        );
        // Previous page.
        assert_eq!(
            apply_start(st(1, ROW_PREV, 3, 47)),
            Some(st(14, ROW_PREV, 2, 47))
        );
        assert_eq!(
            apply_start(st(1, ROW_PREV, 0, 47)),
            Some(st(1, ROW_PREV, 0, 47))
        );
    }

    #[test]
    fn focus_walks_land() {
        for count in [15, 16, 47, 60] {
            let s0 = RegionState {
                index: 0,
                row: 0,
                page: 0,
                count,
            };
            for page in 0..s0.pages() {
                let base = RegionState { page, ..s0 };
                for from in 0..base.on_page() {
                    for row in [ROW_REGIONS, ROW_PREV, ROW_NEXT] {
                        let s = RegionState {
                            index: from,
                            row,
                            ..base
                        };
                        for to in 0..base.on_page() {
                            let w = focus_walk(s, to).expect("reachable");
                            let end = replay(s, &w);
                            assert_eq!((end.row, end.index), (0, to), "{s:?} -> {to}");
                            let n: u32 = w.iter().map(|(_, n)| n).sum();
                            assert!(n <= 7, "{s:?} -> {to}: {n}");
                        }
                        assert_eq!(focus_walk(s, base.on_page()), None);
                    }
                }
            }
        }
    }

    #[test]
    fn page_walks_turn_and_return() {
        let s0 = st(0, 0, 0, 47);
        for page in 0..4 {
            for from in 0..st(0, 0, page, 47).on_page() {
                let s = st(from, 0, page, 47);
                for (dir, want) in [(PageDir::Prev, page - 1), (PageDir::Next, page + 1)] {
                    match page_walk(s, dir) {
                        Some(w) => {
                            assert!(w.ends_with(&[(Press::Start, 1), (Press::Up, 1)]));
                            let end = replay(s, &w);
                            assert_eq!(end.page, want, "{s:?} {dir:?}");
                            assert_eq!(end.row, ROW_REGIONS);
                            assert!(end.valid());
                        }
                        None => assert!(want < 0 || want >= s0.pages(), "{s:?} {dir:?}"),
                    }
                }
            }
        }
        // A single page has no page to turn to.
        assert_eq!(page_walk(st(0, 0, 0, 15), PageDir::Next), None);
        assert_eq!(page_walk(st(0, 0, 0, 15), PageDir::Prev), None);
        // Already on the arrow row: START + UP.
        assert_eq!(
            page_walk(st(3, ROW_NEXT, 0, 47), PageDir::Next),
            Some(vec![(Press::Start, 1), (Press::Up, 1)])
        );
    }

    #[test]
    fn tap_plans() {
        let s = st(4, 0, 1, 47);
        assert_eq!(plan_tap(s, Target::Region(4), true), RegionPlan::Start);
        assert_eq!(
            plan_tap(s, Target::Region(9), true),
            RegionPlan::Instant { index: 9 }
        );
        assert_eq!(
            plan_tap(s, Target::Region(5), false),
            RegionPlan::Presses(vec![(Press::Right, 1)])
        );
        // An arrow lit: the walk (UP first), even with the routine.
        let lit = st(4, ROW_NEXT, 1, 47);
        assert_eq!(
            plan_tap(lit, Target::Region(4), true),
            RegionPlan::Presses(vec![(Press::Up, 1)])
        );
        // Off the page / nothing.
        assert_eq!(
            plan_tap(st(0, 0, 3, 47), Target::Region(2), true),
            RegionPlan::Ignore
        );
        assert_eq!(plan_tap(s, Target::Nothing, true), RegionPlan::Ignore);
        // Arrows and swipes turn pages.
        assert!(matches!(
            plan_tap(s, Target::Arrow(PageDir::Next), true),
            RegionPlan::Presses(_)
        ));
        assert!(matches!(
            plan_page(s, PageDir::Prev),
            RegionPlan::Presses(_)
        ));
        assert_eq!(
            plan_page(st(0, 0, 0, 47), PageDir::Prev),
            RegionPlan::Ignore
        );
        assert_eq!(
            plan_tap(st(0, 0, 0, 0), Target::Region(0), true),
            RegionPlan::Ignore
        );
    }
}
