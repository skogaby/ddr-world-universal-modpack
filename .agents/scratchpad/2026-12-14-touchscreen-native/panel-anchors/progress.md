# Progress: panel-anchors (Step 7 task 02)

- [x] `SignatureStore::derive_select_panels` (from `derive_ui_tree`), each value fail-closed:
      `difficulty_panel_active_offset` (DifficultyPanel slot 4 entry gate, 0x2E0 ×7),
      `folder_panel_input_ready_offset` (FolderPanel slot 4, 0xD0 ×7),
      `folder_frame_confirm_offset` (FolderFrame slot 4: the `CMP qword [r+disp32],0; JZ`
      right after the intro/outro `INC dword [r+0x24]`; 0x1E8 on 20260721+, 0x1D8 on 20250805 /
      20260224 where the intro check is inlined and the base is R12 → SIB form),
      `folder_switch_sound_{play,name}` (string operand byte-exact; play routine equals the
      wheel's `music_move_sound_play` on every build — no `[~]` line).
- [x] `ui_tree::{difficulty_panel_active, folder_panel_ready, folder_frame_armed}`;
      `select_grid_child` → `Busy` for a FolderPanel grid while not ready.
- [x] `semantic::play_folder_switch_sound` + `ActuationCmd::FolderSwitchSound`.
- [x] Sweep: `logs/sweep.log` ALL GREEN ×7 (first pass: frame test missing on 20250805 /
      20260224 → generalised to a byte scan, re-swept green); `logs/shape_diff.log` clean.

Status: Complete (uncommitted — maintainer commits manually)
