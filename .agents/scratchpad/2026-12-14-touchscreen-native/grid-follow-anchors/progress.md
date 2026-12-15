# Progress: grid-follow-anchors

- [x] `derive_grid_follow` (`src/core/signatures.rs`, from `derive_ui_tree` after
      `derive_grid_selection`): onUpdate's first call (`MOVZX EDX,[RCX+dirty]; CALL`) →
      `grid_follow_target_offset_fn`; follow / target x,y / axis / rate / offset x,y read once
      each by opcode shape inside it, the easing's five offset operands cross-checked, order
      target < follow < rate < axis < offset < cur_index; publishes `grid_follow_*` (0x100,
      0xE8, 0x120, 0x140, 0x150) all-or-nothing; `GridFollowLayout` + `grid_follow_layout()`.
- [x] `ui_tree`: `GridScroll`, `grid_scroll`, `grid_set_rate`, `grid_add_offset`,
      `grid_follow_available`; `GameTree::write_f64` (probed `memory::is_writable`).
- [x] Sweep ALL GREEN ×7 (values identical on every build); shape_diff identical through 0x180
      for `grid_follow_target_offset_fn` and `grid_on_update`. Bytes confirmed identical (rel32
      aside) on all 7 builds with a PE dump before writing the shapes.

Status: Complete (uncommitted — maintainer commits manually)
