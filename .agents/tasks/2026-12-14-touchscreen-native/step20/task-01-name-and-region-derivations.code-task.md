# Task: Dancer-Name and Region Step Derivations

## Description
Derive, per build, what the touch layer needs to type a dancer-name key and focus a region
the way the game does: the keyboard cursor, the keyboard / confirm sub-states, the window's
active flag, a check of the key / word tables, and the region cursor fields plus the game's
own `region_set_visible`.

## Background
Sweep F §4.1 (R72): no typing routine exists; the safe route is a cursor write + the game's
diff-driven old/new key relabel + START. §4.2 (R73): `region_set_visible` is callable (the
unique user of `region%02d_usr/region_%s_usr`); paging is START on an arrow row. 20250805
shifts the cursor (0x1d8) and the sub-states (0xf / 0xc) and the region fields (0x1dc..).

## Reference Documentation
**Required:**
- Design: .agents/planning/2026-12-14-touchscreen-native/design/detailed-design.md (R72, R73)

## Technical Requirements
1. `entry_steps::StepLayout` exposes ids 63 / 64; `NAME_KEY_CHARS` / `NAME_KEY_WORDS`.
2. `derive_eam_name`: head / jump table, keyboard case (move-sound LEA), confirm case
   (`view_open(…, 99, 10)`), view + active offsets, table check (`eam_name_tables`).
3. `derive_eam_region`: dispatch (cursor state 1), `update_keyboard_view` among the step's
   calls (index / row / page / codes), `region_set_visible` verified (string, vector, body).
4. `EamEntryLayout.{name, region}`; fail closed per group.

## Acceptance Criteria
1. Sweep ALL GREEN on every build; values per build as the decomp / Ghidra show.

Status: Complete (uncommitted — maintainer commits manually)
