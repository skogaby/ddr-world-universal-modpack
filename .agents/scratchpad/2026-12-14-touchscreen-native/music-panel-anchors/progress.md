# Progress: music-panel-anchors

- [x] Read `MusicPanel::handleInput` (MusicPanel primary-vtable slot 4) on 20250805 /
      20260915 / 20261124 in Ghidra: instruction-identical bodies (only rel32s / RIP targets
      differ). The move SE is inline: `lock_current_item(mgr)` → `lookup_string(item, &out,
      "move", "se_select_music_move")` → a 20 ms check inlined → `play_voice_by_name(2, name,
      2, 1)`; `play_voice_by_name`'s own mode 2 is that same check, so the mod calls mode 2.
- [x] `derive_music_panel_input` in `derive_ui_tree`: seven short shapes inside a 0x320
      window, each unique and in order. Publishes `music_panel_handle_input`,
      `music_panel_input_ready_offset` (0x129), `music_panel_grid_offset` (0xC0; its
      `cur_index` read must equal `grid_cur_index_offset`) and, all-or-nothing,
      `music_move_sound_{manager,lock_item,lookup,free,play}` (string operands must read
      exactly "move" / "se_select_music_move"; manager cross-checked against
      `selectmusic_model`, warn-only). `MusicMoveSoundSites` + accessors.
- [x] Sweep (7 builds incl. 20261124): ALL GREEN, every new name on every build, manager ==
      `selectmusic_model` everywhere. `shape_diff.py`: `lock_item` / `lookup` bodies diverge on
      20250805 / 20260224 at +0x6 / +0x12 (their internal field offsets) — no match+N reads;
      the mod only calls them.

Status: Complete (uncommitted — maintainer commits manually)
