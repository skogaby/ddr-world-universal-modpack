# Progress: entry-select (Step 16)

- [x] RE (decomp 20260915 + raw byte scans of all 7 builds): `LanguageWindowActor::onUpdate`
      0xa5250 (jump table on the +0x58 stack; state 3 = choosing; ONE `lang_select_switch` call,
      direction picked into EDX first, then `CMP [RSI+0xc0],0; JL`), `lang_select_switch` 0xa5cb0
      (langs +0xa0/+0xa8, index +0xc0, `language_names` = lang1_usr/lang2_usr/lang3_usr on every
      build; clamped, no wrap; plays voice + select sound per step from the second call on).
      `SelectStyleSequence::onUpdate` 0xb0bf0 (DEC-chain switch on +0x78; state 1 = input, calls
      `player_side_entry_decide(&seq+0x248)`; state 2 = payment), decide 0xb2a20 (started[2] at
      entry+0xC). Root grid / rows found by structure (discover → GridPanel whose children are
      GridPanels holding StylePanels). `find_nearest_valid` → `update_selection` → the StylePanel's
      own select callback (mode + voice) runs only when its row is selected, hence root-then-row
      for the other page (the game's `advance_node_if_last` order).
- [x] Signatures `lang_select_switch`, `language_window_step_switch`, `player_side_entry_decide`,
      `select_style_step_head`; `derive_entry_select` (two fail-closed groups); RTTI
      PreEntrySequence / LanguageWindowActor. Sweep ALL GREEN ×7 (gaps unchanged at 34), all 12
      values identical on every build; shape_diff: the 4 new signatures byte-identical through 0x180.
- [x] `ui_tree::entry` (`mode_screen`, `language_actor`, `language_window`, `language_jump`),
      `ActuationCmd::LanguageStep{target}`, pure `select_taps` / `mode_select_logic` /
      `language_logic` (22 new tests), `controllers/{mode_select,language}.rs`, gates.

Status: Complete (uncommitted — maintainer commits manually)
