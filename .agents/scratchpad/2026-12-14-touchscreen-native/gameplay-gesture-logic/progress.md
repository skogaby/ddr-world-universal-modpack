# Progress: gameplay-gesture-logic

- [x] Tests (accept, shapes, dispatch, keys, sides, tap guard, lockout) — 7 tests
- [x] `src/mods/touch_controls/controllers/gameplay_logic.rs`
- [x] Harness mount (`CONTROLLER_MODULES` += `gameplay_logic.rs`)

## TDD record
- Tests written first; harness failed to compile (110 errors: no items) as expected.
- Implementation; first run 223/224 — the test expected a rejected (one-tap) double-tap to
  leave its tap counted; the recognizer starts a new pair after any DoubleTap, so consuming
  both counts is right — test corrected. Harness 224/224.

## Deviations
- `shapes` requests swipe only with Quick Restart/Fail on and double-tap only with Training on
  (design: "swipe + double-tap"); same behaviour, no unused shape.
- Added a per-key 300 ms press interval and the this-scene tap guard (not in R30's text; both
  conservative).

Status: Complete (uncommitted — maintainer commits manually)
