# Progress: operator rows logic (R85)
- [x] Tests first: 16 tests against the planned API; first run failed to compile (missing
      `classify` / `rows` / `bands` / `hit` / `plan_tap` / `Stepper`) — the expected failure.
- [x] Implementation; harness touch 404 → 420, all green, no warnings in the new file.
- Decision: the band cap is one pitch (`max(h, smallest gap)`), not ¾ of it — the end rows of the
  main menu then reach a full row beyond their text (generous, per the task).
- Live fix (task 03): disabled rows stay rows (`enabled: false`) so they keep their band; +1 test (426).
- Decision: a tap on the focused row (or the chosen YES / NO) is ENTER only once the cursor
  rested there `SETTLE_MS` (300 ms, as R81's money settle) — a fast double tap moves only.
Status: Complete (uncommitted — maintainer commits manually)
