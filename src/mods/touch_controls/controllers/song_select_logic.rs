//! Song-select decisions (design R21, R22–R24, R26 window detection, R29, R44) —
//! the part of `song_select.rs` that needs no game memory.
//!
//! - [`active_window`]: which window owns input, from the View's panels
//!   and whether each is effectively enabled. The game disables every
//!   hidden panel (and the wheel while an overlay is open), so no View
//!   field offsets are needed: an enabled overlay panel wins (everything
//!   is then ignored, R29); otherwise exactly one of the music / folder /
//!   difficulty panels must be enabled (two at once = a transition =
//!   `None`).
//! - [`WheelTaps::plan`]: what a tap on a wheel item means, through the
//!   shared commit rule (`focus.rs`): an unselected item is selected
//!   (`GridSelect` + move sound); the selected item, or the item a
//!   previous tap is still focusing, commits START for the tapping side —
//!   queued behind that selection while it has not run yet. A selection
//!   the executor dropped (stale target, relayout busy window) forgets the
//!   focus, so the next tap selects again instead of committing. Commits
//!   of one side are at least [`COMMIT_INTERVAL_MS`] apart, so a triple
//!   tap never sends a second START into the difficulty window. A tap on
//!   the current item while another item's selection is still queued
//!   selects it (the queued START would otherwise land on the other item).
//! - **The spot rule (double-tap on a moving wheel).** Selecting a card in
//!   another row scrolls the wheel at once (the game eases the current card
//!   to its fixed row within a few frames), so a quick second tap at the
//!   same place lands on a *different* card. A tap inside the rectangle the
//!   pending item had when it was tapped, within the focus's pending window
//!   (`focus::PENDING_COMMIT_MS` after the selection), therefore counts as a
//!   tap on that item: double-tapping a card is "this one, go" wherever the
//!   wheel has moved it.
//! - [`on_wheel`] / [`Presses`]: the same lesson for drags and long
//!   presses — whether a contact is on the wheel is decided at its Down
//!   (music window, inside the MusicPanel's band) and kept for its life.
//!   [`surface_at`] extends it to the folder carousel (D32) and each
//!   player's difficulty list (D34).
//!
//! Pure and `crate::`-free; mounted by `scripts/validate_touch_controls.sh`.

use super::super::focus::{FocusTracker, ItemTap, TapIntent, PENDING_COMMIT_MS};

/// Minimum time between two song-select STARTs of one side.
pub const COMMIT_INTERVAL_MS: u64 = 1000;

/// A View child panel as the controller classifies it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelKind {
    Music,
    Folder,
    Difficulty,
    /// The dan entrance (GradePreparePanel, in the difficulty panel's slot
    /// in the Grade folder).
    DanEntrance,
    /// Options, filter, sort or stage-skip overlay.
    Overlay,
    Other,
}

/// The window receiving input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Window {
    Music,
    Folder,
    Difficulty,
    DanEntrance,
    Overlay,
    None,
}

/// The active window from `(panel, effectively enabled)` pairs.
pub fn active_window(panels: &[(PanelKind, bool)]) -> Window {
    if panels.iter().any(|&(k, on)| on && k == PanelKind::Overlay) {
        return Window::Overlay;
    }
    let mut found: Option<Window> = None;
    for &(kind, on) in panels {
        if !on {
            continue;
        }
        let w = match kind {
            PanelKind::Music => Window::Music,
            PanelKind::Folder => Window::Folder,
            PanelKind::Difficulty => Window::Difficulty,
            PanelKind::DanEntrance => Window::DanEntrance,
            PanelKind::Overlay | PanelKind::Other => continue,
        };
        if found.is_some_and(|f| f != w) {
            return Window::None;
        }
        found = Some(w);
    }
    found.unwrap_or(Window::None)
}

/// A canvas rectangle `(x0, y0, x1, y1)`.
pub type Area = (f64, f64, f64, f64);

fn contains(r: Area, (x, y): (f64, f64)) -> bool {
    x >= r.0 && x < r.2 && y >= r.1 && y < r.3
}

/// A selectable wheel item under a tap.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WheelHit<K> {
    pub item: K,
    /// Its parent is the wheel's GridPanel (a child slot exists).
    pub in_grid: bool,
    /// It is the grid's current item.
    pub is_current: bool,
    /// Its rectangle at hit time.
    pub rect: Area,
}

/// One delivered tap.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TapInfo {
    /// Canvas point.
    pub at: (f64, f64),
    /// The attributed side.
    pub side: Option<usize>,
    /// When its contact came down / when the tap was delivered.
    pub down_ms: u64,
    pub now_ms: u64,
}

/// Where the pending item was when it was tapped.
#[derive(Clone, Copy, Debug)]
struct Spot<K> {
    item: K,
    rect: Area,
    selected_ms: u64,
}

/// Where the pending focus's selection command is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dep {
    Queued,
    Ran { ok: bool },
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ignore {
    /// Not the music window (or an overlay is open).
    Window(Window),
    /// No selectable wheel item under the tap.
    NoItem,
    /// No side to attribute the commit to (bot side / no human).
    NoSide,
    /// That side committed less than [`COMMIT_INTERVAL_MS`] ago.
    CommitTooSoon,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TapPlan<K> {
    Ignore(Ignore),
    /// Select `item` (then report the command with [`WheelTaps::selected`]).
    Select {
        item: K,
    },
    /// START for `side`; `behind` = the queued selection to run after.
    Commit {
        side: usize,
        behind: Option<u32>,
    },
}

/// The wheel's tap state (one per controller).
#[derive(Clone, Copy, Debug)]
pub struct WheelTaps<K> {
    focus: FocusTracker<K>,
    /// The selection command of the pending focus.
    pending_cmd: Option<u32>,
    /// The last planned selection's item and rectangle (until `selected`).
    candidate: Option<(K, Area)>,
    /// The pending item's spot (the spot rule).
    spot: Option<Spot<K>>,
    last_commit_ms: [Option<u64>; 2],
}

impl<K: Copy + PartialEq> Default for WheelTaps<K> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K: Copy + PartialEq> WheelTaps<K> {
    pub const fn new() -> Self {
        Self {
            focus: FocusTracker::new(),
            pending_cmd: None,
            candidate: None,
            spot: None,
            last_commit_ms: [None; 2],
        }
    }

    /// Plan a tap on the wheel. `dep` reports where a queued command is.
    pub fn plan(
        &mut self,
        window: Window,
        hit: Option<WheelHit<K>>,
        tap: TapInfo,
        dep: impl Fn(u32) -> Dep,
    ) -> TapPlan<K> {
        self.plan_in(Window::Music, window, hit, tap, dep)
    }

    /// Plan a tap on the grid of window `expect` (the wheel, or the
    /// folder window's carousel): the same commit and spot rules.
    pub fn plan_in(
        &mut self,
        expect: Window,
        window: Window,
        hit: Option<WheelHit<K>>,
        tap: TapInfo,
        dep: impl Fn(u32) -> Dep,
    ) -> TapPlan<K> {
        self.candidate = None;
        if window != expect {
            self.forget();
            return TapPlan::Ignore(Ignore::Window(window));
        }
        if self.pending_cmd.map(&dep) == Some(Dep::Ran { ok: false }) {
            self.forget();
        }
        let hit = match self.spot {
            Some(s)
                if self.focus.pending() == Some(s.item)
                    && contains(s.rect, tap.at)
                    && tap.now_ms < s.selected_ms.saturating_add(PENDING_COMMIT_MS) =>
            {
                Some(WheelHit {
                    item: s.item,
                    in_grid: true,
                    is_current: hit.is_some_and(|h| h.item == s.item && h.is_current),
                    rect: s.rect,
                })
            }
            _ => hit,
        };
        let Some(hit) = hit.filter(|h| h.in_grid) else {
            return TapPlan::Ignore(Ignore::NoItem);
        };
        let pending_dep = self.pending_cmd.map(&dep);
        let other_in_flight =
            pending_dep == Some(Dep::Queued) && self.focus.pending() != Some(hit.item);
        let intent = self.focus.on_tap(
            ItemTap {
                item: hit.item,
                is_current: hit.is_current && !other_in_flight,
                money: false,
                down_ms: tap.down_ms,
            },
            tap.now_ms,
        );
        if intent == TapIntent::Focus {
            self.candidate = Some((hit.item, hit.rect));
            return TapPlan::Select { item: hit.item };
        }
        let behind = match pending_dep {
            Some(Dep::Queued) => self.pending_cmd,
            _ => None,
        };
        self.pending_cmd = None;
        self.spot = None;
        let Some(side) = tap.side.filter(|s| *s < 2) else {
            return TapPlan::Ignore(Ignore::NoSide);
        };
        let Some(last) = self.last_commit_ms.get_mut(side) else {
            return TapPlan::Ignore(Ignore::NoSide);
        };
        if last.is_some_and(|t| tap.now_ms.saturating_sub(t) < COMMIT_INTERVAL_MS) {
            return TapPlan::Ignore(Ignore::CommitTooSoon);
        }
        *last = Some(tap.now_ms);
        TapPlan::Commit { side, behind }
    }

    /// The controller queued the selection of `item` as command `id`
    /// (`None` = the queue refused it). Grid selections run in the same
    /// frame, so the focus counts as applied now.
    pub fn selected(&mut self, item: K, id: Option<u32>, now_ms: u64) {
        let rect = self.candidate.take().filter(|c| c.0 == item).map(|c| c.1);
        match id {
            Some(id) => {
                self.focus.focus_applied(item, now_ms);
                self.pending_cmd = Some(id);
                self.spot = rect.map(|rect| Spot {
                    item,
                    rect,
                    selected_ms: now_ms,
                });
            }
            None => self.forget(),
        }
    }

    /// The item a tap is still focusing.
    pub fn pending(&self) -> Option<K> {
        self.focus.pending()
    }

    /// The wheel moved by drag / fling / mouse wheel: no earlier tap's
    /// focus (or spot) means anything now. The commit lockout stays.
    pub fn forget_focus(&mut self) {
        self.forget();
    }

    fn forget(&mut self) {
        self.focus.clear();
        self.pending_cmd = None;
        self.spot = None;
    }

    /// Drop everything (scene change, controller switch).
    pub fn reset(&mut self) {
        self.forget();
        self.last_commit_ms = [None; 2];
    }
}

/// Whether a contact landing at `at` is on the wheel: the music window
/// owns input and the point is inside the MusicPanel's band.
pub fn on_wheel(window: Window, band: Option<Area>, at: (f64, f64)) -> bool {
    window == Window::Music && band.is_some_and(|b| contains(b, at))
}

/// What a contact landed on, for its drag / long press (decided at its
/// Down, kept for its life).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Surface {
    #[default]
    None,
    /// The song wheel ([`on_wheel`]).
    Wheel,
    /// The folder window's carousel (its cards' band, frame not armed).
    Carousel,
    /// A player's difficulty list (that side).
    DifficultyList(usize),
}

/// Where a contact landing at `at` is: the wheel in the music window, the
/// carousel band in the folder window (not while the confirmation frame
/// is armed — it is modal), a side's list in the difficulty window.
pub fn surface_at(
    window: Window,
    wheel: Option<Area>,
    carousel: Option<Area>,
    frame_armed: bool,
    lists: [Option<Area>; 2],
    at: (f64, f64),
) -> Surface {
    match window {
        Window::Music if on_wheel(window, wheel, at) => Surface::Wheel,
        Window::Folder if !frame_armed && carousel.is_some_and(|b| contains(b, at)) => {
            Surface::Carousel
        }
        Window::Difficulty => lists
            .iter()
            .position(|l| l.is_some_and(|b| contains(b, at)))
            .map_or(Surface::None, Surface::DifficultyList),
        _ => Surface::None,
    }
}

/// Live presses remembered at once (the router admits one contact, or one
/// per half in versus).
pub const MAX_PRESSES: usize = 4;

/// Where a contact came down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Press {
    pub contact: u32,
    pub down_ms: u64,
    /// What it landed on ([`surface_at`] at its Down).
    pub surface: Surface,
}

/// The live contacts' Down facts. Drags and long presses use these, never a
/// later hit test: the wheel may have scrolled under the finger since
/// (the spot rule's lesson).
#[derive(Clone, Debug, Default)]
pub struct Presses {
    v: Vec<Press>,
}

impl Presses {
    pub fn new() -> Self {
        Self {
            v: Vec::with_capacity(MAX_PRESSES),
        }
    }

    pub fn down(&mut self, p: Press) {
        self.v.retain(|x| x.contact != p.contact);
        if self.v.len() >= MAX_PRESSES {
            self.v.remove(0);
        }
        self.v.push(p);
    }

    pub fn get(&self, contact: u32) -> Option<Press> {
        self.v.iter().find(|p| p.contact == contact).copied()
    }

    pub fn on_wheel(&self, contact: u32) -> bool {
        self.surface(contact) == Surface::Wheel
    }

    pub fn surface(&self, contact: u32) -> Surface {
        self.get(contact).map_or(Surface::None, |p| p.surface)
    }

    /// The contact is over: forget (and return) its press.
    pub fn end(&mut self, contact: u32) -> Option<Press> {
        let i = self.v.iter().position(|p| p.contact == contact)?;
        Some(self.v.remove(i))
    }

    pub fn clear(&mut self) {
        self.v.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect_of(item: u32) -> Area {
        let y = f64::from(item) * 200.0;
        (0.0, y, 134.0, y + 190.0)
    }

    fn hit(item: u32, is_current: bool) -> Option<WheelHit<u32>> {
        Some(WheelHit {
            item,
            in_grid: true,
            is_current,
            rect: rect_of(item),
        })
    }

    /// A tap at the centre of `h`'s rectangle (off-canvas without a hit).
    fn plan(
        w: &mut WheelTaps<u32>,
        window: Window,
        h: Option<WheelHit<u32>>,
        side: Option<usize>,
        down_ms: u64,
        now_ms: u64,
        dep: impl Fn(u32) -> Dep,
    ) -> TapPlan<u32> {
        let at = h.map_or((-1.0, -1.0), |h| {
            ((h.rect.0 + h.rect.2) / 2.0, (h.rect.1 + h.rect.3) / 2.0)
        });
        w.plan(
            window,
            h,
            TapInfo {
                at,
                side,
                down_ms,
                now_ms,
            },
            dep,
        )
    }

    fn ran(_: u32) -> Dep {
        Dep::Ran { ok: true }
    }

    #[test]
    fn window_from_enabled_panels() {
        use PanelKind::*;
        assert_eq!(
            active_window(&[(Folder, false), (Music, true), (Difficulty, false)]),
            Window::Music
        );
        assert_eq!(
            active_window(&[(Folder, true), (Music, false)]),
            Window::Folder
        );
        assert_eq!(
            active_window(&[(Difficulty, true), (Other, true)]),
            Window::Difficulty
        );
        // An open overlay owns input even though the wheel's panel is on.
        assert_eq!(
            active_window(&[(Music, true), (Overlay, true)]),
            Window::Overlay
        );
        // Two windows at once: a transition.
        assert_eq!(
            active_window(&[(Music, true), (Difficulty, true)]),
            Window::None
        );
        assert_eq!(
            active_window(&[(Music, false), (Other, true)]),
            Window::None
        );
        assert_eq!(active_window(&[]), Window::None);
        // The Grade folder's entrance takes the difficulty panel's place.
        assert_eq!(
            active_window(&[(Music, false), (DanEntrance, true)]),
            Window::DanEntrance
        );
        assert_eq!(
            active_window(&[(Music, true), (DanEntrance, true)]),
            Window::None
        );
    }

    #[test]
    fn tap_selects_then_tap_again_commits() {
        let mut w = WheelTaps::new();
        assert_eq!(
            plan(&mut w, Window::Music, hit(7, false), Some(0), 0, 60, ran),
            TapPlan::Select { item: 7 }
        );
        w.selected(7, Some(1), 60);
        // Later: the game's current item is 7.
        assert_eq!(
            plan(
                &mut w,
                Window::Music,
                hit(7, true),
                Some(0),
                2000,
                2060,
                ran
            ),
            TapPlan::Commit {
                side: 0,
                behind: None
            }
        );
    }

    #[test]
    fn tapping_the_selected_item_commits_for_the_attributed_side() {
        let mut w = WheelTaps::<u32>::new();
        assert_eq!(
            plan(&mut w, Window::Music, hit(3, true), Some(1), 0, 60, ran),
            TapPlan::Commit {
                side: 1,
                behind: None
            }
        );
    }

    #[test]
    fn a_double_tap_queues_start_behind_the_selection() {
        // Both taps reach the controller before the frame's drain.
        let mut w = WheelTaps::new();
        assert_eq!(
            plan(&mut w, Window::Music, hit(9, false), Some(0), 0, 60, |_| {
                Dep::Queued
            }),
            TapPlan::Select { item: 9 }
        );
        w.selected(9, Some(4), 60);
        assert_eq!(
            plan(
                &mut w,
                Window::Music,
                hit(9, false),
                Some(0),
                70,
                120,
                |_| { Dep::Queued }
            ),
            TapPlan::Commit {
                side: 0,
                behind: Some(4)
            }
        );
    }

    #[test]
    fn a_double_tap_after_the_selection_ran_commits_directly() {
        let mut w = WheelTaps::new();
        plan(&mut w, Window::Music, hit(9, false), Some(0), 0, 150, ran);
        w.selected(9, Some(4), 150);
        // Second tap 230 ms later, began after the first was delivered.
        assert_eq!(
            plan(&mut w, Window::Music, hit(9, true), Some(0), 160, 380, ran),
            TapPlan::Commit {
                side: 0,
                behind: None
            }
        );
    }

    #[test]
    fn a_second_contact_inside_the_lift_grace_never_commits() {
        let mut w = WheelTaps::new();
        plan(&mut w, Window::Music, hit(9, false), Some(0), 0, 150, ran);
        w.selected(9, Some(4), 150);
        assert_eq!(
            plan(&mut w, Window::Music, hit(9, true), Some(0), 120, 290, ran),
            TapPlan::Select { item: 9 }
        );
    }

    #[test]
    fn a_dropped_selection_refocuses_instead_of_committing() {
        // Tapped during the 1 s relayout busy window: the selection was
        // dropped, so a quick second tap must not START the old card.
        let mut w = WheelTaps::new();
        plan(&mut w, Window::Music, hit(5, false), Some(0), 0, 60, ran);
        w.selected(5, Some(2), 60);
        assert_eq!(
            plan(
                &mut w,
                Window::Music,
                hit(5, false),
                Some(0),
                200,
                260,
                |_| { Dep::Ran { ok: false } }
            ),
            TapPlan::Select { item: 5 }
        );
    }

    #[test]
    fn a_pending_focus_still_commits_within_400_ms_when_the_game_snapped() {
        // The selection ran but the game's current item is not the tapped
        // one (yet): the pending rule commits.
        let mut w = WheelTaps::new();
        plan(&mut w, Window::Music, hit(5, false), Some(0), 0, 60, ran);
        w.selected(5, Some(2), 60);
        assert_eq!(
            plan(&mut w, Window::Music, hit(5, false), Some(0), 100, 300, ran),
            TapPlan::Commit {
                side: 0,
                behind: None
            }
        );
        let mut w = WheelTaps::new();
        plan(&mut w, Window::Music, hit(5, false), Some(0), 0, 60, ran);
        w.selected(5, Some(2), 60);
        assert_eq!(
            plan(&mut w, Window::Music, hit(5, false), Some(0), 400, 460, ran),
            TapPlan::Select { item: 5 }
        );
    }

    #[test]
    fn commits_are_spaced_per_side() {
        let mut w = WheelTaps::<u32>::new();
        assert!(matches!(
            plan(&mut w, Window::Music, hit(1, true), Some(0), 0, 60, ran),
            TapPlan::Commit { .. }
        ));
        assert_eq!(
            plan(&mut w, Window::Music, hit(1, true), Some(0), 300, 360, ran),
            TapPlan::Ignore(Ignore::CommitTooSoon)
        );
        // The other side is independent.
        assert!(matches!(
            plan(&mut w, Window::Music, hit(1, true), Some(1), 400, 460, ran),
            TapPlan::Commit { side: 1, .. }
        ));
        assert!(matches!(
            plan(
                &mut w,
                Window::Music,
                hit(1, true),
                Some(0),
                1100,
                1160,
                ran
            ),
            TapPlan::Commit { side: 0, .. }
        ));
    }

    #[test]
    fn other_windows_and_overlays_ignore_taps_and_forget_the_focus() {
        let mut w = WheelTaps::new();
        plan(&mut w, Window::Music, hit(5, false), Some(0), 0, 60, ran);
        w.selected(5, Some(2), 60);
        assert_eq!(
            plan(
                &mut w,
                Window::Overlay,
                hit(5, false),
                Some(0),
                100,
                160,
                ran
            ),
            TapPlan::Ignore(Ignore::Window(Window::Overlay))
        );
        assert_eq!(w.pending(), None);
        // Back on the wheel within 400 ms: no commit from the old focus.
        assert_eq!(
            plan(&mut w, Window::Music, hit(5, false), Some(0), 200, 260, ran),
            TapPlan::Select { item: 5 }
        );
        assert_eq!(
            plan(
                &mut w,
                Window::Difficulty,
                hit(5, true),
                Some(0),
                300,
                360,
                ran
            ),
            TapPlan::Ignore(Ignore::Window(Window::Difficulty))
        );
    }

    #[test]
    fn taps_off_the_wheel_are_ignored() {
        let mut w = WheelTaps::<u32>::new();
        assert_eq!(
            plan(&mut w, Window::Music, None, Some(0), 0, 60, ran),
            TapPlan::Ignore(Ignore::NoItem)
        );
        let off_grid = Some(WheelHit {
            item: 1,
            in_grid: false,
            is_current: true,
            rect: rect_of(1),
        });
        assert_eq!(
            plan(&mut w, Window::Music, off_grid, Some(0), 0, 60, ran),
            TapPlan::Ignore(Ignore::NoItem)
        );
    }

    #[test]
    fn a_commit_needs_a_side() {
        let mut w = WheelTaps::<u32>::new();
        assert_eq!(
            plan(&mut w, Window::Music, hit(1, true), None, 0, 60, ran),
            TapPlan::Ignore(Ignore::NoSide)
        );
        // Selecting needs no side.
        assert_eq!(
            plan(&mut w, Window::Music, hit(2, false), None, 100, 160, ran),
            TapPlan::Select { item: 2 }
        );
    }

    #[test]
    fn the_current_item_is_selected_while_another_selection_is_queued() {
        let mut w = WheelTaps::new();
        plan(&mut w, Window::Music, hit(4, false), Some(0), 0, 60, |_| {
            Dep::Queued
        });
        w.selected(4, Some(8), 60);
        // Item 6 still reads as current (item 4's selection has not run).
        assert_eq!(
            plan(
                &mut w,
                Window::Music,
                hit(6, true),
                Some(0),
                70,
                120,
                |_| { Dep::Queued }
            ),
            TapPlan::Select { item: 6 }
        );
    }

    #[test]
    fn a_refused_selection_forgets_the_focus() {
        let mut w = WheelTaps::new();
        plan(&mut w, Window::Music, hit(4, false), Some(0), 0, 60, ran);
        w.selected(4, None, 60);
        assert_eq!(w.pending(), None);
        assert_eq!(
            plan(&mut w, Window::Music, hit(4, false), Some(0), 100, 160, ran),
            TapPlan::Select { item: 4 }
        );
    }

    #[test]
    fn a_double_tap_commits_the_card_the_wheel_moved_away() {
        // Tap card 7; the wheel scrolls so card 10 now sits under the
        // finger; the quick second tap at the same spot means card 7.
        let mut w = WheelTaps::new();
        let at = (67.0, 1495.0);
        let tap = |down_ms, now_ms| TapInfo {
            at,
            side: Some(0),
            down_ms,
            now_ms,
        };
        assert_eq!(
            w.plan(Window::Music, hit(7, false), tap(0, 60), ran),
            TapPlan::Select { item: 7 }
        );
        w.selected(7, Some(3), 60);
        let moved = Some(WheelHit {
            item: 10,
            in_grid: true,
            is_current: false,
            rect: (0.0, 1400.0, 134.0, 1590.0),
        });
        assert_eq!(
            w.plan(Window::Music, moved, tap(100, 160), ran),
            TapPlan::Commit {
                side: 0,
                behind: None
            }
        );
        // After the pending window the spot no longer counts.
        let mut w = WheelTaps::new();
        w.plan(Window::Music, hit(7, false), tap(0, 60), ran);
        w.selected(7, Some(3), 60);
        assert_eq!(
            w.plan(Window::Music, moved, tap(500, 560), ran),
            TapPlan::Select { item: 10 }
        );
    }

    #[test]
    fn the_spot_rule_needs_the_same_place() {
        let mut w = WheelTaps::new();
        plan(&mut w, Window::Music, hit(7, false), Some(0), 0, 60, ran);
        w.selected(7, Some(3), 60);
        // Card 8 somewhere else, tapped quickly: a new selection.
        assert_eq!(
            plan(&mut w, Window::Music, hit(8, false), Some(0), 100, 160, ran),
            TapPlan::Select { item: 8 }
        );
    }

    #[test]
    fn wheel_motion_forgets_the_focus() {
        let mut w = WheelTaps::new();
        plan(&mut w, Window::Music, hit(7, false), Some(0), 0, 60, ran);
        w.selected(7, Some(3), 60);
        w.forget_focus();
        assert_eq!(w.pending(), None);
        assert_eq!(
            plan(&mut w, Window::Music, hit(7, false), Some(0), 100, 160, ran),
            TapPlan::Select { item: 7 }
        );
    }

    #[test]
    fn the_folder_carousel_uses_the_same_rule_in_its_window() {
        let mut w = WheelTaps::new();
        let tap = |item: u32, down_ms, now_ms| {
            let r = rect_of(item);
            TapInfo {
                at: ((r.0 + r.2) / 2.0, (r.1 + r.3) / 2.0),
                side: Some(0),
                down_ms,
                now_ms,
            }
        };
        assert_eq!(
            w.plan_in(
                Window::Folder,
                Window::Folder,
                hit(3, false),
                tap(3, 0, 60),
                ran
            ),
            TapPlan::Select { item: 3 }
        );
        w.selected(3, Some(1), 60);
        assert_eq!(
            w.plan_in(
                Window::Folder,
                Window::Folder,
                hit(3, true),
                tap(3, 2000, 2060),
                ran
            ),
            TapPlan::Commit {
                side: 0,
                behind: None
            }
        );
        // The wheel's window is another window for the folder planner.
        assert_eq!(
            w.plan_in(
                Window::Folder,
                Window::Music,
                hit(3, true),
                tap(3, 4000, 4060),
                ran
            ),
            TapPlan::Ignore(Ignore::Window(Window::Music))
        );
    }

    #[test]
    fn on_the_wheel_needs_the_music_window_and_the_band() {
        let band = (439.0, 0.0, 841.0, 720.0);
        assert!(on_wheel(Window::Music, Some(band), (640.0, 700.0)));
        assert!(!on_wheel(Window::Music, Some(band), (200.0, 300.0)));
        assert!(!on_wheel(Window::Music, None, (640.0, 300.0)));
        assert!(!on_wheel(Window::Overlay, Some(band), (640.0, 300.0)));
        assert!(!on_wheel(Window::Difficulty, Some(band), (640.0, 300.0)));
    }

    #[test]
    fn surfaces_by_window() {
        let wheel = Some((439.0, 0.0, 841.0, 720.0));
        let carousel = Some((0.0, 225.0, 1280.0, 425.0));
        let lists = [
            Some((100.0, 200.0, 400.0, 500.0)),
            Some((880.0, 200.0, 1180.0, 500.0)),
        ];
        let at = |w, armed, p| surface_at(w, wheel, carousel, armed, lists, p);
        assert_eq!(at(Window::Music, false, (640.0, 300.0)), Surface::Wheel);
        assert_eq!(at(Window::Music, false, (200.0, 300.0)), Surface::None);
        assert_eq!(at(Window::Folder, false, (100.0, 300.0)), Surface::Carousel);
        assert_eq!(at(Window::Folder, false, (100.0, 600.0)), Surface::None);
        assert_eq!(at(Window::Folder, true, (100.0, 300.0)), Surface::None);
        assert_eq!(
            at(Window::Difficulty, false, (200.0, 300.0)),
            Surface::DifficultyList(0)
        );
        assert_eq!(
            at(Window::Difficulty, false, (900.0, 300.0)),
            Surface::DifficultyList(1)
        );
        assert_eq!(at(Window::Difficulty, false, (640.0, 300.0)), Surface::None);
        assert_eq!(at(Window::Overlay, false, (640.0, 300.0)), Surface::None);
    }

    #[test]
    fn a_press_keeps_where_it_landed() {
        // The spot rule for drags and long presses: a contact is "on the
        // wheel" by its Down, wherever the wheel has moved since.
        let mut p = Presses::new();
        p.down(Press {
            contact: 1,
            down_ms: 10,
            surface: Surface::Wheel,
        });
        p.down(Press {
            contact: 2,
            down_ms: 20,
            surface: Surface::Carousel,
        });
        assert!(p.on_wheel(1));
        assert!(!p.on_wheel(2));
        assert_eq!(p.surface(2), Surface::Carousel);
        assert_eq!(p.surface(9), Surface::None);
        assert!(!p.on_wheel(3));
        assert_eq!(p.end(1).map(|x| x.down_ms), Some(10));
        assert!(!p.on_wheel(1));
        assert_eq!(p.end(1), None);
        // Bounded: the oldest press is forgotten.
        for c in 10..10 + MAX_PRESSES as u32 + 1 {
            p.down(Press {
                contact: c,
                down_ms: 0,
                surface: Surface::Wheel,
            });
        }
        assert!(!p.on_wheel(10));
        assert!(p.on_wheel(10 + MAX_PRESSES as u32));
        p.clear();
        assert!(!p.on_wheel(10 + MAX_PRESSES as u32));
    }
}
