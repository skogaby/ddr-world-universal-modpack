# Progress: pixel-drag-math

- [x] `src/mods/touch_controls/controllers/pixel_drag_math.rs`: `Axis` / `transpose` / `along`
      (columns planned as rows by `wheel_math::plan_step`), `neighbours`, `crossing` (half
      pitch), `rebase`, `resist` (half rate past an end, ≤ 120 px), `fling_distance` (Step 6's
      row count, continuous), `Momentum` (exponential, release speed, snapped onto an item,
      hands over below 30 px/s), `Follow` (drag → settle / coast → done).
- [x] Harness mount; 10 tests (crossings both axes, re-basing, ends, calibration vs the
      row-stepped fling at 5481 / 2564 / 800 px/s, frame-rate independence, coast crossing count
      and landing, end stops, cancel).

## TDD record
- Tests and module drafted together (new file); first run 9/10 — the zero-length "settle"
  coast did not finish within one tick → explicit `Settle` phase. After the live run the coast
  tail was cut (hand-over below `COAST_STOP_SPEED`); tests updated (landing within 20 px,
  < 3 s).

Status: Complete (uncommitted — maintainer commits manually)
