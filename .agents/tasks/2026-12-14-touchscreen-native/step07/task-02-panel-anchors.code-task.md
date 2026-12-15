# Task: Panel Anchors — DifficultyPanel active, FolderPanel ready, FolderFrame armed, folder switch sound

## Description
Derive per build, from the resolved primary vtables' input slot (slot 4), the three panel
state fields Step 7 needs and the folder window's switch sound; expose them through
`ui_tree`; make `select_grid_child` refuse a folder-grid selection while the FolderPanel
drops input. Sweep all builds.

## Background
Ghidra on 20260915:
- `DifficultyPanel::handleInput` (0x1147d0): `CMP byte [RCX+0x2e0],0; MOV RBX,RDX; MOV RDI,RCX;
  JNZ; INC dword [RDX+0x24]` — `is_active`.
- `FolderPanel::handleInput` (0x146cf0): `CMP byte [RCX+0xd0],0; MOV RDI,RDX; MOV RSI,RCX; JNZ;
  INC dword [RDX+0x24]` — input ready; later `MOV R8D,2; LEA RDX,["se_select_music_folder_switch"];
  MOV R9D,1; MOV ECX,R8D; CALL play_voice_by_name`.
- `FolderFrame::handleInput` (0x13ec70): `CALL in_intro_or_outro; TEST AL,AL; JZ; INC dword
  [RBX+0x24]; CMP qword [RDI+0x1e8],0; JZ` — the confirm callback's impl pointer (armed).

## Technical Requirements
1. `SignatureStore::derive_select_panels` (called from `derive_ui_tree`): one unique shape
   match per slot-4 window, disp range / alignment checks, string operand verified
   byte-exact; publish `difficulty_panel_active_offset`, `folder_panel_input_ready_offset`,
   `folder_frame_confirm_offset`, resolve `folder_switch_sound_play` + `folder_switch_sound_name`;
   typed accessors. Fail-closed per field with one `[-]` line.
2. `ui_tree::{difficulty_panel_active, folder_panel_ready, folder_frame_armed}` (class-checked,
   `None` when underived); `SelectReject::Busy` for a FolderPanel grid while not ready.
3. `semantic::play_folder_switch_sound()` (FolderPanel's call shape; silent when unresolved).

## Acceptance Criteria
1. `cargo check` clean; `validate_signatures.sh` green on all builds (incl. 20261124) for the
   new names; `shape_diff.py` clean for every `match+N` read.

## Metadata
- **Complexity**: Medium
- **Labels**: signatures, ui_tree
- **Required Skills**: Rust, x86-64
