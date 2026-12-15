# Progress: router-and-advance

- [x] `gates.rs` + tests (3 tests; harness 91/91)
- [x] actuation queue + executor (MenuPulse / MenuHold / MenuSteps / PinpadPulse)
- [x] `Controller` trait, `advance` controller
- [x] router (gates, admission, orphaning, selection, shapes, frame drain)
- [x] mod (settings, params ownership, log_input, rows, DEFAULT_OFF_MODS, lib.rs)
- [x] smx-hardware ownership hooks
- [x] Gate: `cargo check` 0 warnings, `cargo fmt`, `ONLY=dll ./build.sh` clean
- [x] Live (../mac-click-scripts/progress.md)

## Deviations
- `ActuationCmd` uses `input_manager::MenuButton` (= `menu_pacing::MenuButton`) rather than a
  second enum.
- Advance rate limit (500 ms / in-flight) added (R66-style, conservative).
- Scene 34 (EAM_EXIT "Your game is over — Enter") is not in R20's list and waits for START;
  left untouched (design), flagged in the feature progress.md.

Status: Complete (uncommitted — maintainer commits manually)
