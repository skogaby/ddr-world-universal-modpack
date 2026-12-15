# Progress: menu-button-producer

- [x] Pacing tests + model (`src/services/menu_pacing.rs`), mounted in the harness
- [x] input_manager producer API + dispatcher integration
- [x] `cargo check` clean (no warnings)
- [x] Live check — producer START reached RESULTS_DETAIL and FINAL_RESULTS (see ../mac-click-scripts/progress.md)

Status: Complete (uncommitted — maintainer commits manually)

## TDD record
- Tests and model written in one pass; review before the first run caught Pulse/Hold
  requests never leaving the queue (only Steps popped) — fixed, then 13/13 green (harness 82).

## Deviations
- Added `request_menu_steps`, `menu_requests_idle`, `clear_menu_requests`,
  `menu_injection_state` (design names only pulse/hold + "paced steps").
- Minimum hold also 50 ms wall time; pulse release capped below 450 ms (see context.md).
