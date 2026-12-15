# Task: Song-Select Panels Logic — difficulty, ten-key legend, folder window (pure)

## Description
Create the pure decision file `src/mods/touch_controls/controllers/song_select_panels.rs`
behind design R25–R27: the AFP clip name tables (difficulty slots, their "current" marker,
the ten-key legend keys), the difficulty planner (tap slot → UP/DOWN steps, tap current →
ready, option row → back to the list first), the per-side difficulty target that the
controller drives one re-evaluated action at a time, the ten-key hit (key + owning side),
the folder-card hit inset, and the folder confirmation frame's gesture mapping. Generalise
`song_select_logic::WheelTaps::plan` so the folder carousel reuses the same commit rule and
spot rule.

## Background
- DifficultyPanel (research B §3.2, decomp `DifficultyPanel.cpp`): five slots per player
  drawn by AFP clips `difficulty%dp_usr/dif%02d_usr` (visible for slot < count) in the
  panel's own layer (`music_difficulty_root`); slot k ↔ `difficulty_values[k]`. UP (code 3)
  steps the index −1, DOWN (4) +1, both clamped; a player on the option row (`i1a8 = 1`)
  moves the option cursor instead, and LEFT/RIGHT change the row (P1: RIGHT → list, P2: LEFT
  → list). The refresh shows `<slot>/current_ef1_usr` only on the selected slot while the
  player is on the list row — the derivation-free "current slot" oracle. START on the list
  row readies that player. Any press un-readies. Input is swallowed for 0.3 s after open.
- TenkeyPanel (research B §6): `side_%dp_usr/tenkey%dp_usr/tenkey%s_usr`, names "0".."9",
  "00" (key index 0..=10; pinpad 10 = "00").
- FolderPanel: horizontal GridPanel of FolderCards (244×270 Component rects; the drawn card
  ends ≈ 40 px above the rect's bottom at 242 px height — Step 4 live note). FolderFrame
  (always a FolderPanel child) is "armed" while its confirm callback is set: LEFT/RIGHT
  choose yes/no, START confirms.

## Reference Documentation
**Required:**
- Design: .agents/planning/2026-12-14-touchscreen-native/design/detailed-design.md (R25–R27, R44, §4.3 song_select)
- .agents/scratchpad/2026-12-14-touchscreen-research/B_song_select.md §3, §4.2, §6

## Technical Requirements
1. Name tables: `difficulty_slot_path(side, slot)`, `difficulty_current_path(side, slot)`,
   `tenkey_path(side, key)`, `DIFFICULTY_SLOTS = 5`, `TENKEY_KEYS = 11`; `None` out of range.
2. `steps_to(cur, target) -> Option<(Dir, u32)>` (Up/Down, |Δ|, None when equal).
3. `DifficultyTargets`: per side, `tap(side, slot, cur, now)` → Ready / Target set; `next(side,
   cur, idle, now)` → at most one action (`Steps`, `ToList`, `Start`, `Done`, `GiveUp`), spaced
   ≥ a settle interval after the previous action, bounded attempts and deadline; a second tap
   on the targeted slot within the pending window (R44) adds "then ready".
4. `tenkey_hit(rects, at) -> Option<(side, key)>` over the visible rects (first hit wins);
   `slot_hit(rects, at)` likewise for difficulty slots.
5. `folder_card_hit_rect(rect)` (bottom trimmed to the drawn card); `frame_action(gesture)`:
   tap → Start, swipe Left/Right → Left/Right, Up/Down → none.
6. `WheelTaps::plan_in(expect, …)` with `plan` = `plan_in(Window::Music, …)` (existing tests
   unchanged).
7. Pure, `crate::`-free; mounted in `scripts/validate_touch_controls.sh`.

## Acceptance Criteria
1. Harness green with new tests: name tables (incl. "00", out of range), steps_to both
   directions, option-row ToList per side, re-evaluation after a swallowed step, give-up,
   double-tap then-ready, ready on the current slot, legend side ownership, folder inset,
   frame mapping, a folder WheelTaps instance selecting/committing in `Window::Folder`.

## Metadata
- **Complexity**: Medium
- **Labels**: touch, song-select, pure
- **Required Skills**: Rust
