//! Scene ID constants and lookup for DDR World.
//!
//! Scene IDs are 0-indexed and **canonical**: the numbering of the
//! 20260721–20261027 builds' `createNextSequence` switch. Other builds number
//! their scenes differently (20250805 / 20260224 lack canonical 39;
//! 20261124 removed `SelectMusicTerminateSequence`, canonical 26/48/50, so
//! GAMEPLAY is the game's 27 there), and `services::scene_manager`
//! translates the game's ids at the hook boundary with the layout derived in
//! `core::scene_layout` — every API that hands out or accepts a scene id
//! speaks canonical ids. A canonical scene a build lacks never appears; a
//! build-only scene with no canonical slot surfaces as
//! `core::scene_layout::UNMAPPED_BASE + raw`. The one place that needs the
//! game's own (1-indexed) id is `agcs::Sequence::finish` —
//! `scene_manager::game_scene_id_1idx` converts.
//!
//! Full per-build table: `docs/ddr_world_scene_ids.md`.

/// Base of the ids `scene_manager` gives build-only scenes (mirrors
/// `core::scene_layout::UNMAPPED_BASE`; `scene_manager` asserts the two
/// agree — this file stays dependency-free for the host harnesses).
pub(crate) const UNMAPPED_BASE: i32 = 1000;

fn scene_label(scene_id: i32) -> Option<&'static str> {
    Some(match scene_id {
        0 => "NOW_LOADING",
        1 => "HARDWARE_CHECK",
        2 => "PRE_SPLASH_BLACK_1",
        5 => "PRE_SPLASH_BLACK_2",
        6 => "PRE_SPLASH_BLACK_3",
        7 => "WARNING_SPLASH",
        8 => "KONAMI_SPLASH",
        9 => "BEMANI_SPLASH",
        10 => "EAMUSEMENT_SPLASH",
        11 => "RSA_SPLASH",
        12 => "SONG_LICENSES",
        13 => "ANNIVERSARY_SPLASH",
        14 => "TITLE_SCREEN",
        15 => "HOW_TO_PLAY",
        16 => "ATTRACT_DEMO",
        18 => "LANGUAGE_TO_MODE_INTERSTITIAL",
        19 => "EAM_ENTRY",
        20 => "MODE_SELECT",
        21 => "CAUTION",
        24 => "CAUTION_TO_SONG_INTERSTITIAL",
        25 => "SONG_SELECT",
        26 => "SONG_TO_STAGE_INTERSTITIAL",
        27 => "STAGE_INDICATOR",
        28 => "GAMEPLAY",
        29 => "STAGE_RESULT",
        30 => "RESULTS_DETAIL",
        31 => "STAGE_WAIT",
        32 => "FINAL_RESULTS",
        33 => "FINAL_TO_THANKS_INTERSTITIAL",
        34 => "EAM_EXIT",
        35 => "THANK_YOU",
        41 => "START_TO_LANGUAGE_INTERSTITIAL",
        42 => "LANGUAGE_SELECT",
        _ => return None,
    })
}

pub fn get_scene_name(scene_id: i32) -> String {
    match scene_label(scene_id) {
        Some(name) => name.to_string(),
        None if scene_id >= UNMAPPED_BASE => {
            format!("BUILD_ONLY_RAW_{}", scene_id - UNMAPPED_BASE)
        }
        None => format!("UNKNOWN_{}", scene_id),
    }
}

#[allow(dead_code)]
pub mod scene {
    pub const NOW_LOADING: i32 = 0;
    pub const HARDWARE_CHECK: i32 = 1;
    pub const WARNING_SPLASH: i32 = 7;
    pub const TITLE_SCREEN: i32 = 14;
    pub const ATTRACT_DEMO: i32 = 16;
    /// The select-music `LoadingSequence` (kind 2, load mask 0x6000):
    /// `getNextID` → SONG_SELECT. Runs both after CAUTION and on every
    /// Wait→select hop of the play cycle. Quick Fail's skip-results path
    /// redirects 29 → 24 to land here straight from the FAILED banner.
    pub const CAUTION_TO_SONG_INTERSTITIAL: i32 = 24;
    pub const SONG_SELECT: i32 = 25;
    /// `SelectMusicTerminateSequence` — the song-decided hold between the
    /// wheel and the stage loader. **Absent on 20261124+** (the game goes
    /// 25 → 27 directly); use [`is_stage_entry`] for "the player committed
    /// a song and song select is handing off to the stage".
    pub const SONG_TO_STAGE_INTERSTITIAL: i32 = 26;
    /// The stage `LoadingSequence` (masks 0x8000 / 0x32000; shows the stage
    /// shutter) whose `getNextID` builds GAMEPLAY. Quick Restart's fast
    /// path `finish`es into it.
    pub const STAGE_INDICATOR: i32 = 27;
    /// `DancePlaySequence`.
    pub const GAMEPLAY: i32 = 28;
    // Naming note (no rename — existing mods depend on the current names and
    // values): 29 `STAGE_RESULT` is actually the post-song LoadingSequence
    // (the only loader that loads the `scene_result` BM2D package), and 30
    // `RESULTS_DETAIL` is the real ResultSequence. The quick-logout mod relies
    // on 29's loader behaviour: it `finish`es into it plus a one-shot
    // redirect 30 → 32 to reach FINAL_RESULTS with the package resident.
    pub const STAGE_RESULT: i32 = 29;
    pub const RESULTS_DETAIL: i32 = 30;
    /// The post-results `WaitSequence` (`GameWork+0xC` stage bump).
    pub const STAGE_WAIT: i32 = 31;
    /// TOTAL RESULTS session summary (`TotalResultSequence`). Requires the
    /// `scene_result` BM2D package to be resident — only the 29 loader loads
    /// it. Never jump here directly from song select.
    pub const FINAL_RESULTS: i32 = 32;
    pub const FINAL_TO_THANKS_INTERSTITIAL: i32 = 33;
    /// `EAmExitRootSequence` — credit/PASELI expire + the `savekind == 3`
    /// e-amusement logout save (per entered side). The logout-save sanitiser
    /// fires on entry to this scene.
    pub const EAM_EXIT: i32 = 34;
    pub const THANK_YOU: i32 = 35;
    pub const START_TO_LANGUAGE_INTERSTITIAL: i32 = 41;
    pub const LANGUAGE_SELECT: i32 = 42;

    /// The song-select → stage hand-off edge: entry to
    /// SONG_TO_STAGE_INTERSTITIAL on builds that have it, or the direct
    /// SONG_SELECT → STAGE_INDICATOR transition on 20261124+ (where 26 is
    /// absent). Exactly one of the two fires per song commit on any build —
    /// 27 is only ever entered from 26 where 26 exists.
    pub fn is_stage_entry(prev: i32, next: i32) -> bool {
        next == SONG_TO_STAGE_INTERSTITIAL || (prev == SONG_SELECT && next == STAGE_INDICATOR)
    }
}

pub const ATTRACT_SCENE_MIN: i32 = 2;
pub const ATTRACT_SCENE_MAX: i32 = 16;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stage_entry_fires_once_per_commit_on_both_layouts() {
        // <= 20261027: 25 -> 26 -> 27 -> 28.
        let old = [(25, 26), (26, 27), (27, 28)];
        assert_eq!(
            old.iter()
                .filter(|(p, n)| scene::is_stage_entry(*p, *n))
                .count(),
            1
        );
        assert!(scene::is_stage_entry(25, 26));
        // 20261124+: 25 -> 27 -> 28.
        let new = [(25, 27), (27, 28)];
        assert_eq!(
            new.iter()
                .filter(|(p, n)| scene::is_stage_entry(*p, *n))
                .count(),
            1
        );
        // Quick Restart's finish into the stage loader is not a commit.
        assert!(!scene::is_stage_entry(28, 27));
    }

    #[test]
    fn names() {
        assert_eq!(get_scene_name(28), "GAMEPLAY");
        assert_eq!(get_scene_name(42), "LANGUAGE_SELECT");
        assert_eq!(get_scene_name(3), "UNKNOWN_3");
        assert_eq!(get_scene_name(1007), "BUILD_ONLY_RAW_7");
        assert_eq!(get_scene_name(-1), "UNKNOWN_-1");
    }
}
