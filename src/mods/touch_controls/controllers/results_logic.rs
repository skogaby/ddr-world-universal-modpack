//! Stage-result detail by touch, pure part (design R57, §4.7 results.rs;
//! coverage sweep G-P1-11, G-P2-4).
//!
//! The decision table. The phase comes from the derived `ResultSequence`
//! state ([`Phase`]); the side from `attribution` (the only human side, or
//! the screen half in versus).
//!
//! | phase | one human side | versus |
//! |---|---|---|
//! | unknown (derivation missed / unreadable) | tap = START (v1) | nothing (v1) |
//! | not the tab phase (intro, score count-up, extra stars, talent measurement result, window queue, closing) | tap = START | own-half tap = START for that side |
//! | tabs | header = jump; arrow = LEFT / RIGHT; `eamu_%dp_usr` = pinpad 1; GraphTab body = pinpad 5; elsewhere = START (closes) | the same targets per half; elsewhere nothing; CONTINUE widget = START |
//!
//! Every per-side START phase the game polls (count-up skip
//! `result_score_count_up`, the window queue's fast-forward, the talent
//! measurement result actor, the extra-stars skip, the closing states)
//! reads only the pressing side's pad or acts on a shared animation, so an
//! own-half START is safe in versus; only the tab phase's START closes
//! both players' windows, which is why versus needs the explicit CONTINUE
//! there. Swipes act in the tab phase only, for the attributed side: the
//! content follows the finger — swipe left = next tab (RIGHT), right =
//! previous (LEFT), up = scroll on (DOWN), down = back (UP).
//!
//! Pure and `crate::`-free (`scripts/validate_touch_controls.sh`).

/// `(x0, y0, x1, y1)` canvas px.
pub type Rect = (f32, f32, f32, f32);

/// The result screen's phase.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// The state could not be read (derivation missed, between objects).
    Unknown,
    /// Any state but the tab phase.
    Other,
    Tabs,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    Up,
    Down,
    Left,
    Right,
}

/// What a touch does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// START for `side`.
    Start(usize),
    /// Jump `side`'s window to tab `index`.
    TabJump {
        side: usize,
        index: usize,
    },
    /// One menu press for `side` (tab step / scroll).
    Press {
        side: usize,
        dir: Dir,
    },
    /// One pinpad key for `side`.
    Pinpad {
        side: usize,
        key: usize,
    },
    Ignore(Why),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// No acting side.
    NoSide,
    /// Versus, unknown phase (v1 did nothing).
    VersusUnknown,
    /// Versus tab phase, outside every target (close = CONTINUE).
    VersusOutside,
    /// The header of the tab already shown.
    CurrentTab,
    /// A swipe outside the tab phase.
    NotTabs,
}

/// One side's tap targets in the tab phase.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SideTargets {
    /// Visible headers: `(tab index, rect)`.
    pub headers: Vec<(usize, Rect)>,
    pub current: usize,
    pub left_arrow: Option<Rect>,
    pub right_arrow: Option<Rect>,
    /// The e-amusement "send now" clip, while shown.
    pub eamu: Option<Rect>,
    /// The current tab's body when it is the GraphTab.
    pub graph: Option<Rect>,
}

pub fn inside(r: Rect, x: f32, y: f32) -> bool {
    x >= r.0 && x < r.2 && y >= r.1 && y < r.3
}

/// The headers a tap may hit: visible ones whose centre lies inside the
/// strip's window (the header grid's own rect; headers scrolled out of it
/// are masked by the tab bar) — every visible one when the strip is
/// unknown or degenerate.
pub fn visible_headers(headers: &[(usize, Rect, bool)], strip: Option<Rect>) -> Vec<(usize, Rect)> {
    let strip = strip.filter(|s| s.2 - s.0 >= 20.0 && s.3 - s.1 >= 8.0);
    headers
        .iter()
        .filter(|(_, r, visible)| {
            let (cx, cy) = ((r.0 + r.2) / 2.0, (r.1 + r.3) / 2.0);
            *visible && r.2 > r.0 && r.3 > r.1 && strip.is_none_or(|s| inside(s, cx, cy))
        })
        .map(|(i, r, _)| (*i, *r))
        .collect()
}

/// A tab-phase target under `(x, y)` for `side`.
pub fn target_at(side: usize, t: &SideTargets, x: f32, y: f32) -> Option<Action> {
    if let Some(&(index, _)) = t.headers.iter().find(|(_, r)| inside(*r, x, y)) {
        return Some(if index == t.current {
            Action::Ignore(Why::CurrentTab)
        } else {
            Action::TabJump { side, index }
        });
    }
    if t.left_arrow.is_some_and(|r| inside(r, x, y)) {
        return Some(Action::Press {
            side,
            dir: Dir::Left,
        });
    }
    if t.right_arrow.is_some_and(|r| inside(r, x, y)) {
        return Some(Action::Press {
            side,
            dir: Dir::Right,
        });
    }
    if t.eamu.is_some_and(|r| inside(r, x, y)) {
        return Some(Action::Pinpad { side, key: 1 });
    }
    if t.graph.is_some_and(|r| inside(r, x, y)) {
        return Some(Action::Pinpad { side, key: 5 });
    }
    None
}

/// A tap at `(x, y)`. `side` = the attributed side (`None` = none acts),
/// `versus` = two human players, `targets[side]` = that side's tab
/// targets (tab phase only).
pub fn plan_tap(
    phase: Phase,
    versus: bool,
    side: Option<usize>,
    targets: &[Option<SideTargets>; 2],
    x: f32,
    y: f32,
) -> Action {
    let Some(side) = side else {
        return Action::Ignore(Why::NoSide);
    };
    match phase {
        Phase::Unknown if versus => Action::Ignore(Why::VersusUnknown),
        Phase::Unknown | Phase::Other => Action::Start(side),
        Phase::Tabs => {
            let hit = targets
                .get(side)
                .and_then(|t| t.as_ref())
                .and_then(|t| target_at(side, t, x, y));
            match hit {
                Some(a) => a,
                None if versus => Action::Ignore(Why::VersusOutside),
                None => Action::Start(side),
            }
        }
    }
}

/// A swipe in direction `dir` (finger motion) for `side`.
pub fn plan_swipe(phase: Phase, side: Option<usize>, dir: Dir) -> Action {
    let Some(side) = side else {
        return Action::Ignore(Why::NoSide);
    };
    if phase != Phase::Tabs {
        return Action::Ignore(Why::NotTabs);
    }
    let press = match dir {
        Dir::Left => Dir::Right,
        Dir::Right => Dir::Left,
        Dir::Up => Dir::Down,
        Dir::Down => Dir::Up,
    };
    Action::Press { side, dir: press }
}

/// Whether the versus CONTINUE widget is shown.
pub fn continue_shown(phase: Phase, versus: bool) -> bool {
    phase == Phase::Tabs && versus
}

/// The phase of a read state (`None` = unreadable).
pub fn phase_of(state: Option<(u32, u32)>) -> Phase {
    match state {
        None => Phase::Unknown,
        Some((state, tab_state)) if state == tab_state => Phase::Tabs,
        Some(_) => Phase::Other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn targets() -> SideTargets {
        SideTargets {
            headers: vec![
                (0, (300.0, 430.0, 420.0, 470.0)),
                (1, (425.0, 430.0, 545.0, 470.0)),
            ],
            current: 1,
            left_arrow: Some((270.0, 430.0, 295.0, 470.0)),
            right_arrow: Some((550.0, 430.0, 575.0, 470.0)),
            eamu: Some((100.0, 600.0, 200.0, 640.0)),
            graph: Some((60.0, 480.0, 600.0, 700.0)),
        }
    }

    #[test]
    fn single_player_table() {
        let t = [Some(targets()), None];
        let tap = |phase, x, y| plan_tap(phase, false, Some(0), &t, x, y);
        assert_eq!(tap(Phase::Unknown, 900.0, 100.0), Action::Start(0));
        assert_eq!(tap(Phase::Other, 900.0, 100.0), Action::Start(0));
        assert_eq!(tap(Phase::Tabs, 900.0, 100.0), Action::Start(0));
        assert_eq!(
            tap(Phase::Tabs, 350.0, 450.0),
            Action::TabJump { side: 0, index: 0 }
        );
        assert_eq!(
            tap(Phase::Tabs, 450.0, 450.0),
            Action::Ignore(Why::CurrentTab)
        );
        assert_eq!(
            tap(Phase::Tabs, 280.0, 450.0),
            Action::Press {
                side: 0,
                dir: Dir::Left
            }
        );
        assert_eq!(
            tap(Phase::Tabs, 560.0, 450.0),
            Action::Press {
                side: 0,
                dir: Dir::Right
            }
        );
        // e-amusement send beats the graph body it sits on.
        assert_eq!(
            tap(Phase::Tabs, 150.0, 620.0),
            Action::Pinpad { side: 0, key: 1 }
        );
        assert_eq!(
            tap(Phase::Tabs, 300.0, 550.0),
            Action::Pinpad { side: 0, key: 5 }
        );
        // Targets only matter in the tab phase.
        assert_eq!(tap(Phase::Other, 350.0, 450.0), Action::Start(0));
        assert_eq!(
            plan_tap(Phase::Tabs, false, None, &t, 1.0, 1.0),
            Action::Ignore(Why::NoSide)
        );
        // Without targets (tab bar unreadable): START, as v1.
        assert_eq!(
            plan_tap(Phase::Tabs, false, Some(1), &t, 350.0, 450.0),
            Action::Start(1)
        );
    }

    #[test]
    fn versus_table() {
        let mut p2 = targets();
        for h in p2.headers.iter_mut() {
            h.1 .0 += 640.0;
            h.1 .2 += 640.0;
        }
        p2.eamu = None;
        p2.graph = None;
        p2.left_arrow = None;
        p2.right_arrow = None;
        let t = [Some(targets()), Some(p2)];
        let tap = |phase, side, x, y| plan_tap(phase, true, Some(side), &t, x, y);
        assert_eq!(
            tap(Phase::Unknown, 0, 100.0, 100.0),
            Action::Ignore(Why::VersusUnknown)
        );
        // G-P1-11: per-side START phases (count-up, queue, talent, extra).
        assert_eq!(tap(Phase::Other, 0, 100.0, 100.0), Action::Start(0));
        assert_eq!(tap(Phase::Other, 1, 1000.0, 100.0), Action::Start(1));
        assert_eq!(
            tap(Phase::Tabs, 0, 100.0, 100.0),
            Action::Ignore(Why::VersusOutside)
        );
        assert_eq!(
            tap(Phase::Tabs, 1, 990.0, 450.0),
            Action::TabJump { side: 1, index: 0 }
        );
        // P1's targets never answer for P2.
        assert_eq!(
            tap(Phase::Tabs, 1, 350.0, 450.0),
            Action::Ignore(Why::VersusOutside)
        );
        assert!(continue_shown(Phase::Tabs, true));
        assert!(!continue_shown(Phase::Tabs, false));
        assert!(!continue_shown(Phase::Other, true));
        assert!(!continue_shown(Phase::Unknown, true));
    }

    #[test]
    fn swipes() {
        let s = |phase, dir| plan_swipe(phase, Some(1), dir);
        assert_eq!(
            s(Phase::Tabs, Dir::Left),
            Action::Press {
                side: 1,
                dir: Dir::Right
            }
        );
        assert_eq!(
            s(Phase::Tabs, Dir::Right),
            Action::Press {
                side: 1,
                dir: Dir::Left
            }
        );
        assert_eq!(
            s(Phase::Tabs, Dir::Up),
            Action::Press {
                side: 1,
                dir: Dir::Down
            }
        );
        assert_eq!(
            s(Phase::Tabs, Dir::Down),
            Action::Press {
                side: 1,
                dir: Dir::Up
            }
        );
        assert_eq!(s(Phase::Other, Dir::Left), Action::Ignore(Why::NotTabs));
        assert_eq!(s(Phase::Unknown, Dir::Left), Action::Ignore(Why::NotTabs));
        assert_eq!(
            plan_swipe(Phase::Tabs, None, Dir::Left),
            Action::Ignore(Why::NoSide)
        );
    }

    #[test]
    fn header_filter_and_phase() {
        let strip = Some((300.0, 430.0, 560.0, 470.0));
        let h = [
            (0, (300.0, 430.0, 420.0, 470.0), true),
            (1, (425.0, 430.0, 545.0, 470.0), true),
            (2, (550.0, 430.0, 670.0, 470.0), true), // centre outside: masked
            (3, (175.0, 430.0, 295.0, 470.0), true), // masked
            (4, (320.0, 430.0, 400.0, 470.0), false), // invisible
            (5, (320.0, 430.0, 320.0, 470.0), true), // empty
        ];
        let got: Vec<usize> = visible_headers(&h, strip).iter().map(|x| x.0).collect();
        assert_eq!(got, vec![0, 1]);
        let all: Vec<usize> = visible_headers(&h, None).iter().map(|x| x.0).collect();
        assert_eq!(all, vec![0, 1, 2, 3]);
        let degenerate: Vec<usize> = visible_headers(&h, Some((0.0, 0.0, 5.0, 5.0)))
            .iter()
            .map(|x| x.0)
            .collect();
        assert_eq!(degenerate, vec![0, 1, 2, 3]);
        assert_eq!(phase_of(None), Phase::Unknown);
        assert_eq!(phase_of(Some((20, 20))), Phase::Tabs);
        assert_eq!(phase_of(Some((19, 19))), Phase::Tabs);
        assert_eq!(phase_of(Some((13, 20))), Phase::Other);
    }
}
