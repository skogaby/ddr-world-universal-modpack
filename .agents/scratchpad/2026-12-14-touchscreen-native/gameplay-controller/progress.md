# Progress: gameplay-controller

- [x] `quick_restart_or_fail::is_enabled()` (`ENABLED`, set after the input callback registers,
      cleared first in `disable`)
- [x] `training_mode::is_enabled()` (ACTIVE && `bounds::GESTURES_ACTIVE`)
- [x] `touch_controls::gameplay_gestures()` (`GAMEPLAY_GESTURES` mirror, enable + row edits)
- [x] `controllers/gameplay.rs`; `controllers/mod.rs`; router: Gameplay first
- [x] A1 verified in the 20260915 decompilation (see context.md)
- [x] Gate: harness 224/224; `cargo check` 0 warnings; `cargo fmt`; `ONLY=dll ./build.sh` clean
- [x] Live (Mac, three boots) — see the feature `progress.md` Deploy & test log

## Deviations
- Live demo of "swipe right → song select" went through the results screen: the test profile's
  SKIP RESULTS ON FAST EXIT is OFF (the mod's own policy, R30 "fail uses the presser's
  skip-results option"); not changed (profile option).
- Test-only in-game options for the run (autoplay, premium free) were set from the option
  overlay in the test session; they live in the test mod-config's JSON cache (replaced by the
  restored maintainer config) and the server stores no mod options — nothing persisted.

Status: Complete (uncommitted — maintainer commits manually)
