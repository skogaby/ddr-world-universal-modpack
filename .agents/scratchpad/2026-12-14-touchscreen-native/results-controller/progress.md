# Progress: results-controller

- [x] RE (decomp 20260915 `ResultSequence::onUpdate` 0xbc160, `result_score_count_up` 0xbf3a0,
      `result_windows_pad_input` 0xbf570, `move_side` / `scroll_side` 0xbf620 / 0xbf710,
      `WindowActor::onInitialize` / refresh / `move_index` / `scroll_current`; Ghidra on 20260915,
      20261124, 20250805; Python byte scan over all 7 builds). Per-side START states: 13
      count-up, 14 extra stars (either pad, shared animation), 16 talent result actors (own pad),
      18 window queue (own pad), 29 closing; only the tab state (20; **19 on 20250805 /
      20260224**, one state fewer) closes both sides. window_actors 0x498 (0x470 on the two old
      builds); tab index 0xc8, kinds 0xd0, header grid 0x78, tabs 0x88 identical.
- [x] `derive_result_screen` (+ `result_window_actor_move_index`, `result_windows_pad_input`
      AOBs, `ui_vt_graph_tab`); sweep ALL GREEN ×7; shape_diff: only move_side +0x22 (the
      derived window_actors disp32) differs.
- [x] `ui_tree::results`, `ActuationCmd::ResultTab` (game's `result_window_move_side`, own
      sound), pure `results_logic.rs` (5 tests), `results.rs`, gates (30/54 out of advance).

Status: Complete (uncommitted — maintainer commits manually)
