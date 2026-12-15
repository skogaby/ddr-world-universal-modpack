# Progress: direct options-tab jump (R93)
- [x] RE re-checked (research H §A): `move_cursor` writes index (+0) / value (+0x10) only,
      walks |steps| enabled slots (wrap at +0x19 loops forever with no enabled slot);
      `settle_cursor`'s `MOV EDX,1; MOV RCX,RSI; CALL` is it on all 7 builds.
- [x] TDD `options_logic::cursor_jump_steps` (+1 test); `OptionTap::TabJump` carries the tab.
- [x] `signatures.rs`: AOBs `option_tab_update`, `option_cursor_move`;
      `derive_option_tab_cursor` (slot 7 of `ui_vt_option_tab`, state disp32, settle → move,
      7 field accesses in order) → `option_tab_cursor_layout()`.
- [x] `ui_tree::option_tab::option_tab_jump` (re-validated OptionTab, probed cursor, lock /
      target-slot checks, one panic-contained call, value confirmed).
- [x] `ActuationCmd::OptionTabJump { tab, side, target, walk }` (refused → the LEFT / RIGHT walk);
      options controller behind the tab-row selection.
- [x] Sweep: 7/7 builds (state 0x1f8); shape_diff clean for the read bytes.
- [x] Live 2026-12-15: tab 1→3, 3→6 (focus on a lane row: GridSelect [0] then the jump), 6→1
      → `OptionTabJump … -> Changed`, the target tab shown with no intermediate tab.
Status: Complete (uncommitted — maintainer commits manually)
