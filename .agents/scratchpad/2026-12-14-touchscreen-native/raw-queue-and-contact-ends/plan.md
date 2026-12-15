# Plan: raw-queue-and-contact-ends

Status: Approved 2026-12-14 (verified upstream approval — plan + design approved, generated task)

## Tests
- queue: in-order below capacity; full of Moves + Down → oldest Move dropped, Down kept first;
  new Move replaces oldest Move; full of Down/Up → Move/Wheel/Secondary dropped, Cancel queued
  (len 257); Wheel displaced by a lifecycle event before growing; lifecycle dropped only past
  256+64; drain budget 64 of 100 in order, 36 left.
- gesture: long-press then lift → Cancel; moved out of slop (tap-only) → Cancel; moved, swipe
  requested, no swipe geometry → Cancel; one closing event per contact for tap / drag / swipe /
  long-press traces. Step 1 tests asserting silence updated.

## Implementation
- `queue.rs` `RawQueue` (VecDeque, `const fn new`, `reserve()` for no realloc on the WndProc).
- `gesture.rs` `ended()`: LongPressed → Cancel; Moved → Swipe or Cancel (`swipe()` returns bool).
