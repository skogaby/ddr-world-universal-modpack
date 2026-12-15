# Plan: gesture-recognizer

Status: Approved 2026-12-14 (covered by the approved design + plan; auto mode)

Test scenarios (gesture.rs `#[cfg(test)]`): defaults = R3 schema; tap at grace expiry (230 ms
no, 231 ms yes); mouse tap immediate; long press at 500 ms replacing the tap; unrequested /
lifted long press; stalled batch long press; drag start at slop exit, no jump, DragEnd; moved
contact never a tap; mouse slop 8 vs touchscreen 20; fling 1000 px/s kept, 500 dropped, 9000
capped to 6000; swipe left/right/up, too short / drift / 710 ms rejected; hold-then-swipe;
second contact disqualifies; swipe only when requested (DragEnd then Swipe when both);
double-tap after grace at the first point; too slow / too far / held > 1 s rejected; flutter
(re-attached, and 50 px inside the grace) never forms one; unrequested + no chaining; wheel
accumulation, reversal, rows per notch; secondary; cancel_all and raw cancel.
