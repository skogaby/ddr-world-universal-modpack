# pure-payment-logic (Step 21)

Status: Complete (uncommitted — maintainer commits manually)

- `src/mods/touch_controls/controllers/payment_logic.rs` (14 tests: game step model incl. skips
  / wrap / −2 start, planner reproduces the game steps and refuses unreachable targets, decision
  table, phases, CONFIRM gate / ids / placement never near an item) and
  `SelectTaps::plan_money` (money never commits: single, double, tap-again). Mounted in
  `scripts/validate_touch_controls.sh`; harness 367/367.
