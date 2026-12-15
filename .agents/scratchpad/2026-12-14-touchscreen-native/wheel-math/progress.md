# Progress: wheel-math

- [x] `src/mods/touch_controls/controllers/wheel_math.rs`: `plan_step` (rows by top edge,
      nearest selectable row, nearest centre x, tie → lower index, pitch = |Δtop| ≥ 16 px),
      `finger_dir` / `wheel_dir`, `Fling` (first step at release, 60 ms ×1.25, speed /1.25,
      ≤ 32 steps), `fling_schedule`, `WheelMotion` (drag → wheel → fling, one step per
      `next`, end of list stops, remainder dropped at drag end, cancel / reversal).
- [x] Harness mount (`CONTROLLER_MODULES += wheel_math.rs`); 19 new tests; harness 159/159.

## TDD record
- Tests and implementation were drafted in one edit (the module did not exist, so no
  separate red run was recorded); the first harness run passed 159/159.

## Deviations
- Sub-notch wheel accumulation is not re-implemented here: `touch_input::gesture` already
  accumulates deltas per 120 and multiplies by `wheel_rows_per_notch` (its test
  `wheel_deltas_accumulate_per_notch`). This file paces the resulting rows.

Status: Complete (uncommitted — maintainer commits manually)
