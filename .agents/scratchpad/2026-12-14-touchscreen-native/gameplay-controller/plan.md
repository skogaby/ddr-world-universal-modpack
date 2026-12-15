# Plan: gameplay-controller

Status: Approved 2026-12-14 (approved planning: task from code-task-generator, plan + design Approved)

## Tests
- Pure behaviour is task 01's harness (accept / shapes / dispatch / sides / guards).
- Engine-facing: no harness (AGENTS.md) — `cargo check`, `ONLY=dll ./build.sh`, then the Mac
  live run: FF / RW double-taps, swipe left restart, swipe right fail, mod off → its gesture
  inert, hold-then-swipe / slow swipe / swipe up / far double-tap / plain taps → nothing.

## Approach
- `is_enabled()` accessors (atomics) in both mods; `touch_controls::gameplay_gestures()` mirror.
- `controllers/gameplay.rs` maps `TouchEvent` → `gameplay_logic::Gesture`, pushes
  `ActuationCmd::PinpadPulse`; registered first in the router.
