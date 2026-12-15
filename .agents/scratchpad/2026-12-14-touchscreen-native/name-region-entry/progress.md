# name-region-entry (Step 20, R72 / R73)

Status: Complete (uncommitted — maintainer commits manually)

- Tasks: `.agents/tasks/2026-12-14-touchscreen-native/step20/` (01 derivations, 02 pure
  planners, 03 wiring).
- Ghidra (20260915 / 20261124 / 20250805): name step jump table n 0x15 / 0x15 / 0x11;
  keyboard 0x13 / 0x13 / 0xf, confirm 0x10 / 0x10 / 0xc; cursor 0x1fc / 0x1fc / 0x1d8; view
  0x108, active 0xb8 everywhere. Region index / row / page / codes 0x200 / 0x204 / 0x208 /
  0x210 (0x1dc / 0x1e0 / 0x1e4 / 0x1e8 on 20250805); `region_set_visible` 0xa0d10 / 0xa0e60 /
  0x99750 — all reproduced by the sweep on all 7 builds.
- The relabel's null word: the game formats `sprintf_s("%s", NULL)` = "(null)" for the
  back / decide keys; replicated verbatim.
- Harness 352/352; sweep ALL GREEN ×7 (37 gaps, unchanged); shape_diff: region_set_visible
  diverges on 20250805 at +0x3F (its codes displacement, derived per build).
