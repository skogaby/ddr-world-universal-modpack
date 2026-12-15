# Plan: mac-click-scripts

Status: Approved 2026-12-14 (verified upstream approval — see ../menu-button-producer/context.md)

No harness (macOS UI automation). Checks: argument validation (usage on wrong arity, reject
non-numbers and off-canvas points), `game_mouse window` vs the hook's geometry line, a click at
canvas (640,360) logged by the hook at ≈ (640,360), off-centre points (67,67), (235,627),
(900,399) landing on the SMX overlay buttons / halves as expected; then the Step 3 demo.
