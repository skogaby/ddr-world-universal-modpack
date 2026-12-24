# Mod audit for battle scenes

Date: 2026-12-23. Read from `src/`. Nothing has been run in a battle.

Canonical scenes: matching screen 45/58, battle song select 47 (own pick) and 49 (this stage's song),
stage loader 51, **battle play 52**, results loader 53, results 54, stage advance 55, total results 56.
Normal equivalents: 25, 27, 28, 29, 30, 31, 32.

## 1. Player settings load (not visual, but blocks everything else)

`services/custom_options_persistence.rs` applies a carded-in player's saved mod options only on entry
to SONG_SELECT (25). A player who goes straight into battle never enters 25, so **their mod options
would not load at all**. The same applies to `webui_options`, `movie_size_customization` and
`services/versus_mirror`. This must be fixed before any visual mod can behave correctly in battle.

## 2. Keyed on the play scene number: small change

| Module | Today | In battle |
|---|---|---|
| `s_marvelous` | Arms on 28 and the attract demo | Not armed |
| `power_user_statistics` + its widget | Resets and shows on 28, keeps showing through 29/30 | Never shown |
| `playfield_styling`, `player_perspective` | Latch options on 28 | Stay at defaults |
| `overlay_element_styling` | Clears its clip list on 28 | Works, but the list isn't cleared |
| `per_song_judgement_offsets` | Arms on 28; refuses event modes explicitly | Off |
| `audio_clock/game.rs` | 28 and the attract demo | Off |
| `services/stepmania` | Clean-up on leaving 28 | Not needed (injected songs are excluded, D6) |

Fix: shared helpers in `types/scenes.rs` (is play / results / song select / stage entry, normal or
battle). `touch_controls/gates.rs` already lists both sets of numbers.

## 3. Keyed on song select (25): small change each

`music_wheel_song_length`, `s_marvelous/lamp_badge`, `per_song_judgement_offsets/ui`,
`services/wheel_cards`, `series_filter_scroll`, `classic_difficulty`. Need a check of what the screen
shows in scene 49, where the song is already fixed.

## 4. Independent of the scene: expected to work as they are

`center_arrows_single` (HUD layout builder, shared by both play scenes), `note_types_expansion`
(judge and chart hooks; uses only a "not attract" test), `shader_fixes`, `custom_resolution`,
`fps_unlock`.

## 5. Keyed on the normal play class: larger change

`background_dancers` and `ddr_selection` use `song_reset::live_dps()` / `dps_step()`, which recognise
only `DancePlaySequence`. `MatchingDancePlaySequence` has different member offsets and different step
numbers:

| Moment | Normal step | Battle step |
|---|---|---|
| Play start / 3D scene enabled | 5 | 9 |
| In song | 7 | 11 |

They need a second class identity, its own offsets and a step mapping. `ddr_selection` also refuses
event modes on purpose, and its legacy HUDs have not been checked with the battle HUD.

## 6. Suspended in battle (D9, D10, D27)

| Module | Today | Work |
|---|---|---|
| `premium_free` | Freezes the shared stage counter | Unfreeze for the battle, then restore |
| `timer_freeze` | Global patch | Unpatch for battle scenes, then restore |
| `autoplay` | The panel swap is per player, not per scene, so it **would** play in battle | Block the swap. Its score taint is set from the option itself, so saves are already blocked |
| `multiplayer_bot` | Starts from the normal chain | Expected inactive; confirm, and keep the bot side out |
| `song_playback_speed`, `training_mode` | Armed on the normal stage hand-off only | Expected inactive; confirm |
| `quick_restart_or_fail` | Acts only in 28 | Expected inactive; confirm |
| `quick_logout` | Acts only in 25 | Expected inactive |
| `assist_tick` | Arms on 28 | Stays inactive; must not be added to the shared helper |

`two_player_bpl_mode` refuses event modes, so there is no double HUD.
