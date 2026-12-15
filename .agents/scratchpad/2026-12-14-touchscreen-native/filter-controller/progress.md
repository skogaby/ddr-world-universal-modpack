# Progress: filter-controller

- [x] RE (decomp `FilterPanel::handleInput` 0x136050, `FilterCategoryButton::handleInput`
      0x132ed0, `FilterButton::handleInput` 0x134410, resource setup 0x137370, item builder
      `fn_11f600`): focus byte +0x230 changes only inside the panel's handler after the event;
      START/LEFT/RIGHT toggle a category's pressed state; the item grid is rebuilt by a
      category's `select(true)`; VirtualButton visuals `button_return_usr`,
      `button_deselect_all_usr`, `switch_usr/button_usr` all in `filter_root` (+0x140).
- [x] **Decision (no live spike):** keys go to the FilterPanel (not the buttons) via
      `send_key_event`; back to the categories = panel LEFT at the row start
      (`FilterToCategories`, ≤ 8). Keeps the focus byte, pressed state and art as physical
      navigation leaves them.
- [x] `derive_filter_panel` (`filter_panel_input_ready_offset` 0x110, `filter_panel_focus_offset`
      0x230, ×7, cross-checked against the grid null checks and `grid_cur_index_offset`);
      `ui_tree::{filter_panel_ready, filter_panel_category_focus}`; `Kind::Filter` clips;
      `controllers/filter.rs`; song-select delegation; highlight; 200 ms per-side interval.

Status: Complete (uncommitted — maintainer commits manually)
