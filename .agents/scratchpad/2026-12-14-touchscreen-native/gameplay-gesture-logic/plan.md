# Plan: gameplay-gesture-logic

Status: Approved 2026-12-14 (approved planning: task from code-task-generator, plan + design Approved)

## Test scenarios (fail before the file exists)
1. `accepts`: (28, gestures, quick) true; (28, gestures, training) true; (28, gestures, both
   off) false; (28, gestures off, both on) false; 27 / 29 / 25 / -1 false.
2. `shapes`: quick only → swipe only; training only → double_tap only; both → both; never drag,
   long_press, two_finger_tap.
3. Dispatch: Left → key 1, Right → key 3 (quick on); quick off → None; Up/Down → None;
   double-tap x 900 → 9, x 100 → 7, x 640 → 9 (training on); training off → None; gestures off → None.
4. Sides: P1 only → P1 everywhere; P2 only → P2; versus swipe x 100 → P1, x 900 → P2; versus
   double-tap x 900 → P1; P1 + bot P2 swipe at 900 → P1; bot P1 + P2 double-tap → P2.
5. Stateful: DoubleTap with < 2 taps seen → None; with 2 → press, counter reset; repeat of
   the same key < 300 ms → None, ≥ 300 ms → press; another key unaffected; `reset` clears.
