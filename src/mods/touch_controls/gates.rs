//! Router gates and the tap-to-advance scene allowlist (design §4.3
//! router, R13, R20).
//!
//! [`gate`] is the router's fixed gate order — mod enabled, then the mod
//! menu (open = it owns touch, `mod_menu::touch`), then the ark's operator
//! (TEST) menu (any scene: only its five touch buttons act, R68), then a
//! known scene. Only a scene that passes reaches controller selection.
//!
//! [`advance_accepts`] is R20: tap anywhere = START on the safe screens —
//! the attract band and logos (7–16, 37), the in-flow how-to-play (23), the
//! talent-measurement intro (44), the matching cautions (45, 58), the final
//! results (32, 56), the e-amusement exit "Your game is over — Enter"
//! screen (34, which waits for START; added 2026-12-14, after the save) and
//! game over (35). The results detail (30, 54) belongs to the results
//! controller from Step 15 ([`results_accepts`]: any human side entered;
//! R57). Never e-amusement entry (19), mode select /
//! payment (20) or language select (42): from Step 16 mode select and
//! language select belong to their own controllers ([`mode_select_accepts`],
//! [`language_accepts`]; R55 / R56), from Step 18 e-amusement entry to its
//! own ([`entry_accepts`]; R60, contacts one per half:
//! [`per_half_contacts`]), never to tap-to-advance. Ids are canonical
//! (`docs/ddr_world_scene_ids.md`); the named ones are pinned against
//! `types::scenes` in the router. [`pads_allowed`]: the touch pads (R70)
//! show everywhere except gameplay (28) and matching gameplay (52).
//!
//! Pure and `crate::`-free (`scripts/validate_touch_controls.sh`).

use super::attribution::SideState;

pub const WARNING_SPLASH: i32 = 7;
pub const TITLE_SCREEN: i32 = 14;
pub const ATTRACT_DEMO: i32 = 16;
pub const EAM_ENTRY: i32 = 19;
pub const MODE_SELECT: i32 = 20;
/// The in-flow `HowToPlaySequence`.
pub const HOW_TO_PLAY_IN_FLOW: i32 = 23;
pub const RESULTS_DETAIL: i32 = 30;
pub const FINAL_RESULTS: i32 = 32;
/// `EAmExitRootSequence` ("Your game is over — Enter", waits for START).
pub const EAM_EXIT: i32 = 34;
pub const THANK_YOU: i32 = 35;
/// `AdvertiseSequence`.
pub const ADVERTISE: i32 = 37;
pub const LANGUAGE_SELECT: i32 = 42;
/// `TalentMeasurementSequence`.
pub const TALENT_MEASUREMENT: i32 = 44;
/// `MatchingCautionSequence` (two flows).
pub const MATCHING_CAUTION: i32 = 45;
pub const MATCHING_CAUTION_2: i32 = 58;
/// The matching flow's `ResultSequence` / `TotalResultSequence`.
pub const MATCHING_RESULTS_DETAIL: i32 = 54;
pub const MATCHING_FINAL_RESULTS: i32 = 56;
/// `DancePlaySequence` / `MatchingDancePlaySequence`.
pub const GAMEPLAY: i32 = 28;
pub const MATCHING_GAMEPLAY: i32 = 52;

/// Screens where a tap is START for the attributed side.
pub const ADVANCE_SCENES: [i32; 19] = [
    WARNING_SPLASH,
    8,
    9,
    10,
    11,
    12,
    13,
    TITLE_SCREEN,
    15,
    ATTRACT_DEMO,
    HOW_TO_PLAY_IN_FLOW,
    FINAL_RESULTS,
    EAM_EXIT,
    THANK_YOU,
    ADVERTISE,
    TALENT_MEASUREMENT,
    MATCHING_CAUTION,
    MATCHING_FINAL_RESULTS,
    MATCHING_CAUTION_2,
];

/// The stage-result detail screens (the results controller, R57).
pub const RESULTS_SCENES: [i32; 2] = [RESULTS_DETAIL, MATCHING_RESULTS_DETAIL];

/// Screens v1 never acts on (cabinet buttons and the SMX overlay only).
pub const NEVER_SCENES: [i32; 3] = [EAM_ENTRY, MODE_SELECT, LANGUAGE_SELECT];

/// The router's gate verdict for one event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gate {
    /// The mod is off.
    Disabled,
    /// The mod menu is open: touch belongs to it (R34, R35).
    MenuOpen,
    /// The ark's operator (TEST) menu runs: only its touch buttons act
    /// (R68), whatever the scene; corners, pads and controllers are off.
    Operator,
    /// No scene observed yet (`current_scene() < 0`): every controller off.
    SceneUnknown,
    /// Controllers may look at the event.
    Scene(i32),
}

pub fn gate(enabled: bool, menu_open: bool, operator: bool, scene: i32) -> Gate {
    if !enabled {
        Gate::Disabled
    } else if menu_open {
        Gate::MenuOpen
    } else if operator {
        Gate::Operator
    } else if scene < 0 {
        Gate::SceneUnknown
    } else {
        Gate::Scene(scene)
    }
}

/// R20: does tap-to-advance act on `scene`?
pub fn advance_accepts(scene: i32, _sides: SideState) -> bool {
    if NEVER_SCENES.contains(&scene) {
        return false;
    }
    ADVANCE_SCENES.contains(&scene)
}

/// R55: does the mode-select controller act on `scene`? (It also checks
/// the live sequence and its input state per event.)
pub fn mode_select_accepts(scene: i32) -> bool {
    scene == MODE_SELECT
}

/// R56: does the language-select controller act on `scene`?
pub fn language_accepts(scene: i32) -> bool {
    scene == LANGUAGE_SELECT
}

/// R60: does the e-amusement entry controller act on `scene`? (It reads
/// the live windows and their steps per event.)
pub fn entry_accepts(scene: i32) -> bool {
    scene == EAM_ENTRY
}

/// Whether contacts are admitted one per screen half on `scene` (R60:
/// each entry window serves its own side, so two players can enter at
/// once) rather than one at a time.
pub fn per_half_contacts(scene: i32, versus: bool) -> bool {
    versus || scene == EAM_ENTRY
}

/// R70 / sweep §4.7: may the touch pads (and their lower hot corners) show
/// on `scene`? Everywhere but the songs themselves.
pub fn pads_allowed(scene: i32) -> bool {
    scene >= 0 && scene != GAMEPLAY && scene != MATCHING_GAMEPLAY
}

/// R57: does the results controller act on `scene` (a results detail
/// screen with at least one human side)?
pub fn results_accepts(scene: i32, sides: SideState) -> bool {
    RESULTS_SCENES.contains(&scene) && (sides.is_human(0) || sides.is_human(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sides(entered: [bool; 2], bot: [bool; 2]) -> SideState {
        SideState { entered, bot }
    }

    #[test]
    fn gate_order() {
        assert_eq!(gate(false, true, false, 14), Gate::Disabled);
        assert_eq!(gate(false, false, true, -1), Gate::Disabled);
        assert_eq!(gate(true, true, false, -1), Gate::MenuOpen);
        assert_eq!(gate(true, true, true, 14), Gate::MenuOpen);
        assert_eq!(gate(true, false, false, -1), Gate::SceneUnknown);
        assert_eq!(gate(true, false, false, 0), Gate::Scene(0));
        assert_eq!(gate(true, false, false, 32), Gate::Scene(32));
        // The operator menu wins in any scene, also before one is known.
        for scene in [-1, 0, 1, 14, 19, 25, 28] {
            assert_eq!(gate(true, false, true, scene), Gate::Operator);
        }
    }

    #[test]
    fn allowlist_table() {
        let nobody = sides([false, false], [false, false]);
        let p1 = sides([true, false], [false, false]);
        let p2 = sides([false, true], [false, false]);
        let versus = sides([true, true], [false, false]);
        let p1_vs_bot = sides([true, true], [false, true]);
        let bot_only = sides([true, false], [true, false]);
        // (scene, nobody, p1, p2, versus, p1 vs bot, bot only)
        let table: &[(i32, [bool; 6])] = &[
            (7, [true; 6]),
            (8, [true; 6]),
            (13, [true; 6]),
            (14, [true; 6]),
            (15, [true; 6]),
            (16, [true; 6]),
            (23, [true; 6]),
            (32, [true; 6]),
            (34, [true; 6]),
            (35, [true; 6]),
            (37, [true; 6]),
            (44, [true; 6]),
            (45, [true; 6]),
            (56, [true; 6]),
            (58, [true; 6]),
            (30, [false; 6]),
            (54, [false; 6]),
            (19, [false; 6]),
            (20, [false; 6]),
            (42, [false; 6]),
            // Song select, gameplay, loaders, caution, stage result, break
            // time: other controllers or nothing.
            (0, [false; 6]),
            (1, [false; 6]),
            (6, [false; 6]),
            (17, [false; 6]),
            (18, [false; 6]),
            (21, [false; 6]),
            (24, [false; 6]),
            (25, [false; 6]),
            (27, [false; 6]),
            (28, [false; 6]),
            (29, [false; 6]),
            (31, [false; 6]),
            (40, [false; 6]),
            (47, [false; 6]),
            (52, [false; 6]),
            (1007, [false; 6]),
        ];
        let states = [nobody, p1, p2, versus, p1_vs_bot, bot_only];
        for (scene, want) in table {
            for (state, want) in states.iter().zip(want) {
                assert_eq!(
                    advance_accepts(*scene, *state),
                    *want,
                    "scene {scene} sides {state:?}"
                );
            }
        }
    }

    #[test]
    fn lists_are_disjoint() {
        for s in NEVER_SCENES {
            assert!(!ADVANCE_SCENES.contains(&s));
            assert!(!RESULTS_SCENES.contains(&s));
        }
        for s in RESULTS_SCENES {
            assert!(!ADVANCE_SCENES.contains(&s));
        }
    }

    #[test]
    fn results_table() {
        let nobody = sides([false, false], [false, false]);
        let p1 = sides([true, false], [false, false]);
        let p2 = sides([false, true], [false, false]);
        let versus = sides([true, true], [false, false]);
        let p1_vs_bot = sides([true, true], [false, true]);
        let bot_only = sides([true, false], [true, false]);
        for scene in [30, 54] {
            assert!(!results_accepts(scene, nobody));
            assert!(results_accepts(scene, p1));
            assert!(results_accepts(scene, p2));
            assert!(results_accepts(scene, versus));
            assert!(results_accepts(scene, p1_vs_bot));
            assert!(!results_accepts(scene, bot_only));
        }
        for scene in [25, 28, 31, 32, 56] {
            assert!(!results_accepts(scene, versus));
        }
    }

    #[test]
    fn pads_everywhere_but_gameplay() {
        for scene in [0, 7, 14, 19, 20, 25, 27, 29, 30, 32, 42, 51, 53, 56] {
            assert!(pads_allowed(scene), "{scene}");
        }
        assert!(!pads_allowed(28));
        assert!(!pads_allowed(52));
        assert!(!pads_allowed(-1));
    }

    #[test]
    fn contacts_per_half_in_versus_and_entry() {
        assert!(per_half_contacts(19, false));
        assert!(per_half_contacts(25, true));
        assert!(!per_half_contacts(25, false));
        assert!(!per_half_contacts(20, false));
    }

    #[test]
    fn entry_screens_belong_to_their_controllers_only() {
        assert!(mode_select_accepts(20));
        assert!(language_accepts(42));
        for scene in [19, 14, 25, 30, 42] {
            assert!(!mode_select_accepts(scene));
        }
        for scene in [19, 14, 20, 25, 30] {
            assert!(!language_accepts(scene));
        }
        let all = SideState {
            entered: [true, true],
            bot: [false, false],
        };
        assert!(entry_accepts(19));
        for scene in [14, 20, 25, 34, 42] {
            assert!(!entry_accepts(scene));
        }
        assert!(!advance_accepts(19, all) && !results_accepts(19, all));
        assert!(!advance_accepts(20, all) && !advance_accepts(42, all));
        assert!(!results_accepts(20, all) && !results_accepts(42, all));
    }
}
