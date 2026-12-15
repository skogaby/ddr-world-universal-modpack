//! Gameplay gestures — the pure half of `controllers::gameplay` (design
//! R30–R32, §4.3 gameplay.rs; sweep G-P2-6).
//!
//! - [`accepts`]: canonical GAMEPLAY (28) only, with the `gameplay_gestures`
//!   setting on and at least one of `quick-restart-or-fail` / `training-mode`
//!   enabled, or with the opt-in `gameplay_lane_gestures` setting on.
//! - [`shapes`]: swipes while Quick Restart / Fail is enabled or the lane
//!   gestures are on, double-taps while Training Mode is, two-finger taps
//!   while the lane gestures are on; never drag or long press. The swipe /
//!   double-tap geometry (R31: 320 px, drift < half, 700 ms; 400 ms /
//!   80 px, second Down after the grace; held > 1 s or a second contact
//!   disqualifies) is the recognizer's (`touch_input::gesture`).
//! - [`plan`] (R30): swipe left = pinpad 1 (Quick Restart), right = 3 (Quick
//!   Fail); double-tap on the right half (the first tap's point, x ≥ 640) =
//!   9 (fast-forward), left half = 7 (rewind). With the lane gestures on
//!   (G-P2-6): swipe up / down = the lane cover's menu UP / DOWN held
//!   [`COVER_MOVE_HOLD_MS`] (`CoverActor` moves the cover by one unit per
//!   repeat of the UP / DOWN mirror bits 24 / 25, which auto-repeat while
//!   held), a two-finger tap (or a right click) = START (the cover toggle,
//!   trigger bit 23, debounced 0.2 s by the game). Anything whose mod or
//!   setting is off maps to nothing. Hi-speed (menu LEFT / RIGHT, bits
//!   22 / 21) is not mapped: horizontal swipes are Quick Restart / Fail.
//! - Sides (R32): a swipe or two-finger tap acts for the only entered human
//!   side, else the half it started in (Quick Fail reads the presser's SKIP
//!   RESULTS); a double-tap for the only entered human side, else P1
//!   (training mode's versus policy). The multiplayer bot's phantom side is
//!   never the presser.
//! - [`GameplayGestures`]: a double-tap acts only when both of its taps were
//!   seen in this scene (the recognizer's previous-tap record outlives a
//!   scene change, so the stage loader's tap could otherwise pair with
//!   gameplay's), and each action is taken at most once per
//!   [`PRESS_INTERVAL_MS`] — longer than `input_manager`'s 120 ms pulse, so
//!   one gesture is always one press, released before the next.
//!
//! The owning mods keep their own guards (A2): Quick Restart drops a press
//! while a reset is in flight and in the READY window, Training Mode's scrub
//! waits for the song to run and keeps one scrub in flight; score taint is
//! theirs. Lane cover is a stock feature (no taint).
//!
//! Pure and `crate::`-free (`scripts/validate_touch_controls.sh`).

use super::super::attribution::{self, SideState};

/// Canonical GAMEPLAY; pinned against `types::scenes` in `gameplay.rs`.
pub const GAMEPLAY: i32 = 28;
/// Quick Restart's pinpad key.
pub const KEY_RESTART: usize = 1;
/// Quick Fail's pinpad key.
pub const KEY_FAIL: usize = 3;
/// Training Mode's rewind key.
pub const KEY_REWIND: usize = 7;
/// Training Mode's fast-forward key.
pub const KEY_FAST_FORWARD: usize = 9;
/// Shortest time between two presses of one action.
pub const PRESS_INTERVAL_MS: u64 = 300;
/// How long a cover-move swipe holds menu UP / DOWN (the game repeats the
/// move while the button is held; tuned by playtest).
pub const COVER_MOVE_HOLD_MS: u32 = 400;

/// The settings and mod states the controller depends on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GameplayGates {
    /// The `gameplay_gestures` setting.
    pub gestures: bool,
    pub quick_restart_or_fail: bool,
    pub training: bool,
    /// The `gameplay_lane_gestures` setting (lane cover by touch).
    pub lane: bool,
}

/// The gesture shapes to request.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Shapes {
    pub swipe: bool,
    pub double_tap: bool,
    pub two_finger_tap: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwipeDir {
    Left,
    Right,
    Up,
    Down,
}

/// A recognized gameplay gesture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gesture {
    /// `start_x` = where the contact went down.
    Swipe { dir: SwipeDir, start_x: f32 },
    /// `x` = the first tap's point.
    DoubleTap { x: f32 },
    /// A two-finger tap or a right click; `x` = its point.
    TwoFingerTap { x: f32 },
}

/// One pinpad pulse for a side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Press {
    pub side: usize,
    pub key: usize,
}

/// What a gesture does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Pinpad(Press),
    /// Lane cover move: menu UP (`up`) / DOWN held [`COVER_MOVE_HOLD_MS`].
    CoverMove {
        side: usize,
        up: bool,
    },
    /// Lane cover toggle: a menu START pulse.
    CoverToggle {
        side: usize,
    },
}

impl Action {
    /// The press-interval slot: pinpad keys 0..=9, then the cover's
    /// UP / DOWN / START.
    fn slot(self) -> usize {
        match self {
            Action::Pinpad(p) => p.key,
            Action::CoverMove { up: true, .. } => 10,
            Action::CoverMove { up: false, .. } => 11,
            Action::CoverToggle { .. } => 12,
        }
    }
}

/// Does the gameplay controller own touch on `scene`?
pub fn accepts(scene: i32, g: GameplayGates) -> bool {
    scene == GAMEPLAY && ((g.gestures && (g.quick_restart_or_fail || g.training)) || g.lane)
}

pub fn shapes(g: GameplayGates) -> Shapes {
    Shapes {
        swipe: (g.gestures && g.quick_restart_or_fail) || g.lane,
        double_tap: g.gestures && g.training,
        two_finger_tap: g.lane,
    }
}

/// The action a gesture stands for, if any.
pub fn plan(gesture: Gesture, sides: SideState, g: GameplayGates) -> Option<Action> {
    match gesture {
        Gesture::Swipe { dir, start_x } => {
            let side = || attribution::swipe_side(sides, start_x);
            match dir {
                SwipeDir::Left | SwipeDir::Right => {
                    if !(g.gestures && g.quick_restart_or_fail) {
                        return None;
                    }
                    let key = if dir == SwipeDir::Left {
                        KEY_RESTART
                    } else {
                        KEY_FAIL
                    };
                    Some(Action::Pinpad(Press { side: side()?, key }))
                }
                SwipeDir::Up | SwipeDir::Down => {
                    if !g.lane {
                        return None;
                    }
                    Some(Action::CoverMove {
                        side: side()?,
                        up: dir == SwipeDir::Up,
                    })
                }
            }
        }
        Gesture::DoubleTap { x } => {
            if !(g.gestures && g.training) {
                return None;
            }
            let key = if attribution::half(x) == attribution::P2 {
                KEY_FAST_FORWARD
            } else {
                KEY_REWIND
            };
            let side = attribution::double_tap_side(sides)?;
            Some(Action::Pinpad(Press { side, key }))
        }
        Gesture::TwoFingerTap { x } => {
            if !g.lane {
                return None;
            }
            let side = attribution::swipe_side(sides, x)?;
            Some(Action::CoverToggle { side })
        }
    }
}

/// Per-scene gesture state.
#[derive(Clone, Debug, Default)]
pub struct GameplayGestures {
    /// Taps seen since the last double-tap or reset.
    taps: u32,
    /// Per [`Action::slot`]: when it was last taken.
    last_press: [Option<u64>; 13],
}

impl GameplayGestures {
    pub fn new() -> Self {
        Self::default()
    }

    /// A Tap of a contact that began in this scene.
    pub fn on_tap(&mut self) {
        self.taps = self.taps.saturating_add(1);
    }

    /// The action for `gesture` at `now_ms`, after the tap guard and the
    /// per-action interval.
    pub fn on_gesture(
        &mut self,
        gesture: Gesture,
        sides: SideState,
        g: GameplayGates,
        now_ms: u64,
    ) -> Option<Action> {
        if let Gesture::DoubleTap { .. } = gesture {
            let seen = self.taps;
            self.taps = 0;
            if seen < 2 {
                return None;
            }
        }
        let action = plan(gesture, sides, g)?;
        let last = self.last_press.get_mut(action.slot())?;
        if last.is_some_and(|t| now_ms.saturating_sub(t) < PRESS_INTERVAL_MS) {
            return None;
        }
        *last = Some(now_ms);
        Some(action)
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::attribution::{SideState, P1, P2};
    use super::*;

    const ALL: GameplayGates = GameplayGates {
        gestures: true,
        quick_restart_or_fail: true,
        training: true,
        lane: false,
    };

    fn gates(gestures: bool, quick: bool, training: bool) -> GameplayGates {
        GameplayGates {
            gestures,
            quick_restart_or_fail: quick,
            training,
            lane: false,
        }
    }

    fn lane(g: GameplayGates) -> GameplayGates {
        GameplayGates { lane: true, ..g }
    }

    fn sides(entered: [bool; 2], bot: [bool; 2]) -> SideState {
        SideState { entered, bot }
    }

    fn p1() -> SideState {
        sides([true, false], [false, false])
    }

    fn press(side: usize, key: usize) -> Option<Action> {
        Some(Action::Pinpad(Press { side, key }))
    }

    fn swipe(dir: SwipeDir, start_x: f32) -> Gesture {
        Gesture::Swipe { dir, start_x }
    }

    #[test]
    fn accepts_gameplay_only_with_gestures_and_a_mod() {
        assert!(accepts(GAMEPLAY, gates(true, true, false)));
        assert!(accepts(GAMEPLAY, gates(true, false, true)));
        assert!(accepts(GAMEPLAY, ALL));
        assert!(!accepts(GAMEPLAY, gates(true, false, false)));
        assert!(!accepts(GAMEPLAY, gates(false, true, true)));
        for scene in [-1, 0, 25, 26, 27, 29, 30, 47, 1028] {
            assert!(!accepts(scene, ALL), "scene {scene}");
        }
    }

    #[test]
    fn shapes_follow_the_enabled_mods() {
        let s = shapes(gates(true, true, false));
        assert!(s.swipe && !s.double_tap);
        let s = shapes(gates(true, false, true));
        assert!(!s.swipe && s.double_tap);
        let s = shapes(ALL);
        assert!(s.swipe && s.double_tap);
        let s = shapes(gates(false, true, true));
        assert!(!s.swipe && !s.double_tap, "gestures off requests nothing");
        assert!(
            !shapes(ALL).two_finger_tap,
            "two-finger taps only for the lane"
        );
        // The lane gestures add swipes and two-finger taps on their own.
        let s = shapes(lane(gates(false, false, false)));
        assert!(s.swipe && s.two_finger_tap && !s.double_tap);
        let s = shapes(lane(gates(true, false, true)));
        assert!(s.swipe && s.two_finger_tap && s.double_tap);
    }

    #[test]
    fn lane_gestures_alone_make_the_controller_accept() {
        let only_lane = lane(gates(false, false, false));
        assert!(accepts(GAMEPLAY, only_lane));
        assert!(accepts(GAMEPLAY, lane(gates(true, false, false))));
        for scene in [27, 29, 30, 52] {
            assert!(!accepts(scene, only_lane), "scene {scene}");
        }
    }

    #[test]
    fn lane_dispatch_table() {
        let s = p1();
        let on = lane(ALL);
        let up = Some(Action::CoverMove { side: P1, up: true });
        let down = Some(Action::CoverMove {
            side: P1,
            up: false,
        });
        assert_eq!(plan(swipe(SwipeDir::Up, 500.0), s, on), up);
        assert_eq!(plan(swipe(SwipeDir::Down, 500.0), s, on), down);
        assert_eq!(
            plan(Gesture::TwoFingerTap { x: 300.0 }, s, on),
            Some(Action::CoverToggle { side: P1 })
        );
        // Horizontal swipes and double-taps keep their meaning.
        assert_eq!(
            plan(swipe(SwipeDir::Left, 500.0), s, on),
            press(P1, KEY_RESTART)
        );
        assert_eq!(
            plan(swipe(SwipeDir::Right, 500.0), s, on),
            press(P1, KEY_FAIL)
        );
        assert_eq!(
            plan(Gesture::DoubleTap { x: 900.0 }, s, on),
            press(P1, KEY_FAST_FORWARD)
        );
        // Lane only: horizontal swipes and double-taps map to nothing
        // (Quick Restart / Fail and the scrub need `gameplay_gestures`).
        let only_lane = lane(gates(false, true, true));
        assert_eq!(plan(swipe(SwipeDir::Up, 500.0), s, only_lane), up);
        assert_eq!(plan(swipe(SwipeDir::Left, 500.0), s, only_lane), None);
        assert_eq!(plan(Gesture::DoubleTap { x: 900.0 }, s, only_lane), None);
        // Lane off: vertical swipes and two-finger taps map to nothing.
        assert_eq!(plan(swipe(SwipeDir::Up, 500.0), s, ALL), None);
        assert_eq!(plan(Gesture::TwoFingerTap { x: 300.0 }, s, ALL), None);
    }

    #[test]
    fn lane_side_rule() {
        let on = lane(ALL);
        let p2 = sides([false, true], [false, false]);
        let versus = sides([true, true], [false, false]);
        let p1_vs_bot = sides([true, true], [false, true]);
        // The only human side, wherever the gesture is.
        assert_eq!(
            plan(swipe(SwipeDir::Up, 100.0), p2, on),
            Some(Action::CoverMove { side: P2, up: true })
        );
        assert_eq!(
            plan(Gesture::TwoFingerTap { x: 100.0 }, p2, on),
            Some(Action::CoverToggle { side: P2 })
        );
        // Versus: the half it started in.
        assert_eq!(
            plan(swipe(SwipeDir::Down, 900.0), versus, on),
            Some(Action::CoverMove {
                side: P2,
                up: false
            })
        );
        assert_eq!(
            plan(Gesture::TwoFingerTap { x: 100.0 }, versus, on),
            Some(Action::CoverToggle { side: P1 })
        );
        // The bot side is never the presser.
        assert_eq!(
            plan(Gesture::TwoFingerTap { x: 900.0 }, p1_vs_bot, on),
            Some(Action::CoverToggle { side: P1 })
        );
    }

    #[test]
    fn cover_actions_have_their_own_interval() {
        let mut g = GameplayGestures::new();
        let on = lane(ALL);
        let up = swipe(SwipeDir::Up, 500.0);
        let down = swipe(SwipeDir::Down, 500.0);
        let toggle = Gesture::TwoFingerTap { x: 500.0 };
        assert!(g.on_gesture(up, p1(), on, 1000).is_some());
        assert_eq!(g.on_gesture(up, p1(), on, 1100), None);
        assert!(g.on_gesture(down, p1(), on, 1100).is_some());
        assert!(g.on_gesture(toggle, p1(), on, 1100).is_some());
        assert_eq!(g.on_gesture(toggle, p1(), on, 1200), None);
        assert!(
            g.on_gesture(swipe(SwipeDir::Left, 500.0), p1(), on, 1200)
                .is_some(),
            "pinpad keys are independent"
        );
        assert!(g
            .on_gesture(up, p1(), on, 1000 + PRESS_INTERVAL_MS)
            .is_some());
        // A two-finger tap never counts as a double-tap's tap.
        let mut g = GameplayGestures::new();
        g.on_tap();
        assert!(g.on_gesture(toggle, p1(), on, 0).is_some());
        assert_eq!(
            g.on_gesture(Gesture::DoubleTap { x: 900.0 }, p1(), on, 10),
            None
        );
    }

    #[test]
    fn dispatch_table() {
        let s = p1();
        assert_eq!(
            plan(
                Gesture::Swipe {
                    dir: SwipeDir::Left,
                    start_x: 500.0
                },
                s,
                ALL
            ),
            press(P1, KEY_RESTART)
        );
        assert_eq!(
            plan(
                Gesture::Swipe {
                    dir: SwipeDir::Right,
                    start_x: 500.0
                },
                s,
                ALL
            ),
            press(P1, KEY_FAIL)
        );
        assert_eq!(
            plan(
                Gesture::Swipe {
                    dir: SwipeDir::Up,
                    start_x: 500.0
                },
                s,
                ALL
            ),
            None
        );
        assert_eq!(
            plan(
                Gesture::Swipe {
                    dir: SwipeDir::Down,
                    start_x: 500.0
                },
                s,
                ALL
            ),
            None
        );
        assert_eq!(
            plan(Gesture::DoubleTap { x: 900.0 }, s, ALL),
            press(P1, KEY_FAST_FORWARD)
        );
        assert_eq!(
            plan(Gesture::DoubleTap { x: 640.0 }, s, ALL),
            press(P1, KEY_FAST_FORWARD)
        );
        assert_eq!(
            plan(Gesture::DoubleTap { x: 100.0 }, s, ALL),
            press(P1, KEY_REWIND)
        );
        // A mod off: its gestures do nothing, the other's still act.
        let no_quick = gates(true, false, true);
        assert_eq!(
            plan(
                Gesture::Swipe {
                    dir: SwipeDir::Left,
                    start_x: 500.0
                },
                s,
                no_quick
            ),
            None
        );
        assert_eq!(
            plan(
                Gesture::Swipe {
                    dir: SwipeDir::Right,
                    start_x: 500.0
                },
                s,
                no_quick
            ),
            None
        );
        assert_eq!(
            plan(Gesture::DoubleTap { x: 900.0 }, s, no_quick),
            press(P1, KEY_FAST_FORWARD)
        );
        let no_training = gates(true, true, false);
        assert_eq!(plan(Gesture::DoubleTap { x: 900.0 }, s, no_training), None);
        assert_eq!(plan(Gesture::DoubleTap { x: 100.0 }, s, no_training), None);
        assert_eq!(
            plan(
                Gesture::Swipe {
                    dir: SwipeDir::Left,
                    start_x: 500.0
                },
                s,
                no_training
            ),
            press(P1, KEY_RESTART)
        );
        // Gestures off: nothing.
        let off = gates(false, true, true);
        assert_eq!(
            plan(
                Gesture::Swipe {
                    dir: SwipeDir::Left,
                    start_x: 500.0
                },
                s,
                off
            ),
            None
        );
        assert_eq!(plan(Gesture::DoubleTap { x: 900.0 }, s, off), None);
    }

    #[test]
    fn keys_are_the_mods_pinpad_keys() {
        assert_eq!(
            (KEY_RESTART, KEY_FAIL, KEY_REWIND, KEY_FAST_FORWARD),
            (1, 3, 7, 9)
        );
    }

    #[test]
    fn side_rule() {
        let left = |x| Gesture::Swipe {
            dir: SwipeDir::Left,
            start_x: x,
        };
        let p2 = sides([false, true], [false, false]);
        let versus = sides([true, true], [false, false]);
        let p1_vs_bot = sides([true, true], [false, true]);
        let bot_vs_p2 = sides([true, true], [true, false]);
        // The only human side, wherever the gesture is.
        assert_eq!(plan(left(100.0), p2, ALL), press(P2, KEY_RESTART));
        assert_eq!(
            plan(Gesture::DoubleTap { x: 100.0 }, p2, ALL),
            press(P2, KEY_REWIND)
        );
        assert_eq!(plan(left(900.0), p1(), ALL), press(P1, KEY_RESTART));
        // Versus: the swipe's start half; the double-tap is P1's.
        assert_eq!(plan(left(100.0), versus, ALL), press(P1, KEY_RESTART));
        assert_eq!(plan(left(900.0), versus, ALL), press(P2, KEY_RESTART));
        assert_eq!(
            plan(Gesture::DoubleTap { x: 900.0 }, versus, ALL),
            press(P1, KEY_FAST_FORWARD)
        );
        // The bot side is never the presser.
        assert_eq!(plan(left(900.0), p1_vs_bot, ALL), press(P1, KEY_RESTART));
        assert_eq!(plan(left(100.0), bot_vs_p2, ALL), press(P2, KEY_RESTART));
        assert_eq!(
            plan(Gesture::DoubleTap { x: 900.0 }, bot_vs_p2, ALL),
            press(P2, KEY_FAST_FORWARD)
        );
    }

    #[test]
    fn double_tap_needs_two_taps_of_this_scene() {
        let mut g = GameplayGestures::new();
        let dt = Gesture::DoubleTap { x: 900.0 };
        g.on_tap();
        assert_eq!(
            g.on_gesture(dt, p1(), ALL, 1000),
            None,
            "one tap came from another scene"
        );
        g.on_tap();
        g.on_tap();
        assert_eq!(
            g.on_gesture(dt, p1(), ALL, 2000),
            press(P1, KEY_FAST_FORWARD)
        );
        // A rejected double-tap consumes its taps too (the recognizer
        // starts a new pair after it): two new taps are needed.
        g.on_tap();
        assert_eq!(g.on_gesture(dt, p1(), ALL, 3000), None);
        g.on_tap();
        g.on_tap();
        assert_eq!(
            g.on_gesture(dt, p1(), ALL, 3100),
            press(P1, KEY_FAST_FORWARD)
        );
        g.on_tap();
        g.on_tap();
        g.reset();
        assert_eq!(
            g.on_gesture(dt, p1(), ALL, 9000),
            None,
            "reset forgets the taps"
        );
    }

    #[test]
    fn one_press_per_key_per_interval() {
        let mut g = GameplayGestures::new();
        let left = Gesture::Swipe {
            dir: SwipeDir::Left,
            start_x: 500.0,
        };
        let right = Gesture::Swipe {
            dir: SwipeDir::Right,
            start_x: 500.0,
        };
        assert_eq!(g.on_gesture(left, p1(), ALL, 1000), press(P1, KEY_RESTART));
        assert_eq!(
            g.on_gesture(left, p1(), ALL, 1000 + PRESS_INTERVAL_MS - 1),
            None
        );
        assert_eq!(
            g.on_gesture(right, p1(), ALL, 1010),
            press(P1, KEY_FAIL),
            "other keys are independent"
        );
        assert_eq!(
            g.on_gesture(left, p1(), ALL, 1000 + PRESS_INTERVAL_MS),
            press(P1, KEY_RESTART)
        );
        // A gesture that maps to nothing never arms the lockout.
        let mut g = GameplayGestures::new();
        let off = gates(true, false, true);
        assert_eq!(g.on_gesture(left, p1(), off, 1000), None);
        assert_eq!(g.on_gesture(left, p1(), ALL, 1001), press(P1, KEY_RESTART));
        g.reset();
        assert_eq!(
            g.on_gesture(left, p1(), ALL, 1002),
            press(P1, KEY_RESTART),
            "reset clears the lockout"
        );
    }
}
