# Context: gesture-recognizer

Task: `.agents/tasks/2026-12-14-touchscreen-native/step01/task-03-gesture-recognizer.code-task.md`
Approval provenance and commands: as in `../canvas-coordinate-mapping/context.md`.

## Requirements
Design §4.1 gesture.rs, §5.1 types, §5.3 state machine, R11, R12, R13, R31.

## Interpretation / assumptions
- `Recognizer` owns the `ContactTracker`; `feed(&[RawEvent], &CanvasMap, out)` takes one
  frame's batch (enables Move coalescing), `tick(now, out)`, `set_params`, `set_shapes`,
  `cancel_all(out)`.
- Every end is provisional (R12): Tap / DragEnd / Swipe / DoubleTap emit at grace expiry, so a
  fling starts one grace (150 ms touch, 0 mouse) after the lift.
- Tap is reported at the Down point; LongPress at the Down point; DragStart at the first point
  past the slop (no Drag delta covers the slop travel).
- Long press: not while provisionally lifted; also checked against Move/Lift timestamps so a
  stalled batch still fires it. Unrequested long press → a long hold still ends as Tap.
- Swipe geometry is symmetric: Up/Down swipes use the same 320 px / half-drift / 700 ms
  rule (R31 only specifies horizontal; `Direction` has Up/Down for v2 results).
- Double-tap interval = first lift → second down ≤ 400 ms (not down → down); second down ≥
  first lift + first's grace; each tap held ≤ 1 s and non-overlapping; reported after the
  second Tap (the Tap itself is still emitted); pairs don't chain; any non-tap end clears it.
- Wheel: positive rows = wheel away from the user; a direction reversal drops the partial notch.
