# DDR World Scene IDs

0-indexed scene IDs as observed via `TransitionSequence::createNextSequence`
(RDX − 1), which builds the next scene with a jump-table `switch` on the id.

## Canonical vs. raw ids

Konami renumbers that switch whenever a scene is added or removed, so the
same scene has different raw ids on different builds:

| builds | cases | difference from canonical |
|---|---|---|
| 20250805, 20260224 | 58 | no canonical 39 (inserted in 20260721) → canonical 40..=58 are raw −1 |
| 20260721, 20260825, 20260915, 20261027 | 59 | none — **this is the canonical numbering** |
| 20261124 | 56 | all three `SelectMusicTerminateSequence` cases (26, 48, 50) removed → 27..=47 raw −1, 49 raw −2, 51..=58 raw −3 |

The crate speaks **canonical** ids everywhere (`types::scenes::scene`,
`scene_manager` callbacks / redirects / `current_scene`, every log line's
`prev=`/`next=`). `services::scene_manager` translates at the hook boundary
with the `core::scene_layout::SceneLayout` that
`SignatureStore::derive_scene_layout` derives at boot (boot log:
`[+] scene_layout (derived) -- …` and `SceneManager: translating game scene
ids -- …`). The scene-change log line's `raw_next=` is the game's own
1-indexed id. `agcs::Sequence::finish` is the only consumer of raw ids
(1-indexed): convert with `scene_manager::game_scene_id_1idx`.

How the layout is derived: each switch case is fingerprinted by the
`*Sequence` classes it constructs (RTTI names of the vftables LEA'd in the
case's code or in the first 0x180 bytes of the functions it calls), and the
fingerprints are aligned against the canonical (20260915) list in
`core::scene_layout::CANONICAL`. SONG_SELECT (`SelectMusicSequence`) and
GAMEPLAY (`DancePlaySequence`) must align exactly or the layout is refused
(identity fallback, one WARN). A canonical scene with no case on a build is
*absent* (never reported; a redirect/`finish` into it is refused); a new case
with no canonical slot surfaces as `1000 + raw` (`BUILD_ONLY_RAW_n`).

### 20261124: no `SelectMusicTerminateSequence`

The song-decided hold between the wheel and the stage loader is gone (its
work moved into `SelectMusicSequence`, which grew from 0xC8 to 0x100 bytes),
so a song starts with SONG_SELECT → STAGE_INDICATOR (25 → 27 canonical)
instead of 25 → 26 → 27. Code that keys on "the player committed a song"
must use `scene::is_stage_entry(prev, next)`, never `next ==
SONG_TO_STAGE_INTERSTITIAL` alone.

## Canonical table

`class` = the scene-identifying sequence classes the case builds (fingerprint
noise such as the `Entryable<WarningSequence>` helpers omitted); "—" = no
sequence class of its own (built inline / shared code).

| canonical | name (`types::scenes`) | class | 20250805 / 20260224 raw | 20260721–20261027 raw | 20261124 raw |
|---|---|---|---|---|---|
| 0 | NOW_LOADING | ResetSequence | 0 | 0 | 0 |
| 1 | HARDWARE_CHECK (hardware/network checks, operator menu) | LoadingSequence, WaitSequence | 1 | 1 | 1 |
| 2 | PRE_SPLASH_BLACK_1 | LoadingSequence | 2 | 2 | 2 |
| 3 | | LoadingSequence, WaitSequence | 3 | 3 | 3 |
| 4 | | — | 4 | 4 | 4 |
| 5 | PRE_SPLASH_BLACK_2 | LoadCommonEventSequence | 5 | 5 | 5 |
| 6 | PRE_SPLASH_BLACK_3 | LoadingSequence | 6 | 6 | 6 |
| 7 | WARNING_SPLASH | WarningSequence | 7 | 7 | 7 |
| 8 | KONAMI_SPLASH | SimpleLogoSequence ("logo_konami") | 8 | 8 | 8 |
| 9 | BEMANI_SPLASH | BemaniLogoSequence | 9 | 9 | 9 |
| 10 | EAMUSEMENT_SPLASH | SimpleLogoSequence ("logo_eamusement") | 10 | 10 | 10 |
| 11 | RSA_SPLASH | RsaLogoSequence | 11 | 11 | 11 |
| 12 | SONG_LICENSES | LicenseSequence | 12 | 12 | 12 |
| 13 | ANNIVERSARY_SPLASH | AnniversaryLogoSequence ("logo_20th") | 13 | 13 | 13 |
| 14 | TITLE_SCREEN ("Press Start") | TitleSequence | 14 | 14 | 14 |
| 15 | HOW_TO_PLAY | HowToPlaySequence | 15 | 15 | 15 |
| 16 | ATTRACT_DEMO (random-song autoplay) | DemoPlaySequence | 16 | 16 | 16 |
| 17 | | — | 17 | 17 | 17 |
| 18 | LANGUAGE_TO_MODE_INTERSTITIAL | LoadingSequence | 18 | 18 | 18 |
| 19 | EAM_ENTRY | EAmEntryRootSequence | 19 | 19 | 19 |
| 20 | MODE_SELECT (1P / 2P) | SelectStyleSequence | 20 | 20 | 20 |
| 21 | CAUTION | CautionSequence | 21 | 21 | 21 |
| 22 | | LoadingSequence | 22 | 22 | 22 |
| 23 | | HowToPlaySequence | 23 | 23 | 23 |
| 24 | CAUTION_TO_SONG_INTERSTITIAL (select-music loader) | LoadingSequence | 24 | 24 | 24 |
| 25 | SONG_SELECT | SelectMusicSequence | 25 | 25 | 25 |
| 26 | SONG_TO_STAGE_INTERSTITIAL | SelectMusicTerminateSequence | 26 | 26 | — |
| 27 | STAGE_INDICATOR (stage loader + stage shutter) | LoadingSequence | 27 | 27 | 26 |
| 28 | GAMEPLAY | DancePlaySequence | 28 | 28 | 27 |
| 29 | STAGE_RESULT (post-song loader, loads `scene_result`) | — | 29 | 29 | 28 |
| 30 | RESULTS_DETAIL | ResultSequence | 30 | 30 | 29 |
| 31 | STAGE_WAIT (stage bump) | LoadingSequence, WaitSequence | 31 | 31 | 30 |
| 32 | FINAL_RESULTS | TotalResultSequence | 32 | 32 | 31 |
| 33 | FINAL_TO_THANKS_INTERSTITIAL | — | 33 | 33 | 32 |
| 34 | EAM_EXIT (logout save) | EAmExitRootSequence | 34 | 34 | 33 |
| 35 | THANK_YOU | GameOverSequence | 35 | 35 | 34 |
| 36 | | LoadingSequence | 36 | 36 | 35 |
| 37 | | AdvertiseSequence | 37 | 37 | 36 |
| 38 | | LoadingSequence, WaitSequence | 38 | 38 | 37 |
| 39 | | — | — | 39 | 38 |
| 40 | | BreakTimeSequence | 39 | 40 | 39 |
| 41 | START_TO_LANGUAGE_INTERSTITIAL | LoadingSequence | 40 | 41 | 40 |
| 42 | LANGUAGE_SELECT | PreEntrySequence | 41 | 42 | 41 |
| 43 | | — | 42 | 43 | 42 |
| 44 | | TalentMeasurementSequence | 43 | 44 | 43 |
| 45 | | MatchingCautionSequence | 44 | 45 | 44 |
| 46 | | — | 45 | 46 | 45 |
| 47 | | SelectMusicSequence | 46 | 47 | 46 |
| 48 | | SelectMusicTerminateSequence | 47 | 48 | — |
| 49 | | SelectMusicSequence | 48 | 49 | 47 |
| 50 | | SelectMusicTerminateSequence | 49 | 50 | — |
| 51 | | LoadingSequence (shares 27's case body) | 50 | 51 | 48 |
| 52 | | MatchingDancePlaySequence | 51 | 52 | 49 |
| 53 | | LoadingSequence | 52 | 53 | 50 |
| 54 | | ResultSequence | 53 | 54 | 51 |
| 55 | | LoadingSequence, WaitSequence (shares 31's) | 54 | 55 | 52 |
| 56 | | TotalResultSequence | 55 | 56 | 53 |
| 57 | | LoadingSequence (shares 18's) | 56 | 57 | 54 |
| 58 | | MatchingCautionSequence | 57 | 58 | 55 |

Before 2026-12 this note listed the language-select pair as 40/41 — those
were 20250805-era raw ids; canonically they are 41/42.

## Transition chains

Scene transitions fire in chains — a single user action can trigger several
`createNextSequence` calls in quick succession; the final one is the
destination. Typical play cycle (canonical): 24 → 25 → 26 → 27 → 28 → 29 →
30 → 31 → 24 … (20261124: 25 → 27, no 26).
