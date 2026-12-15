# Context: contact-tracking

Task: `.agents/tasks/2026-12-14-touchscreen-native/step01/task-02-contact-tracking.code-task.md`
Approval provenance and commands: as in `../canvas-coordinate-mapping/context.md` (approved plan + design, standing autonomous-run instruction).

## Requirements
Design §4.1 contacts.rs, §5.1, R6 (source policy), R8 (activation click), R9 (bars), R12 (lift grace), R13 (cancel).

## Interpretation / assumptions
- `classify(Delivery, pointer_api) -> Option<Source>` is the pure source policy; capture (Step 2)
  maps each window message to a `Delivery` and decides consumption itself.
- `RawEvent` gains `activation: bool` (the capture-set activation-click flag; design names the
  flag but not the field).
- Ignored contacts need no ignore list: a dropped Down leaves its raw key unknown, and events of
  unknown keys are dropped — also how `cancel_all` keeps a still-down finger from acting later.
- Re-attach matches any lifted contact of the same source (pointer ids change per touch) within
  grace (inclusive) and 40 px, nearest first; expiry is `elapsed > grace`, judged at each raw
  event's timestamp before handling it; grace 0 ends at once.
- Move coalescing = a Move replaces the last emitted event when that is a Move of the same
  contact (so one frame's batch yields ≤ 1 Move per contact run); ring samples < 4 ms apart
  replace each other; release velocity = oldest sample within 100 ms → last.
