# Progress: component-anchors

- [x] Signatures `component_world_pos`, `component_in_view`, `component_update_visibility`.
- [x] `derive_component_layout` (all-or-nothing, uniqueness + opcode-shape + cross-body
      checks): parent 0x60, children 0x68, pos 0x88, size 0xA0, enable 0xB8, visible 0xB9 on
      all 7 builds. `in_view`'s window ends at `RET; INT3` (a lone C3 sits inside
      `MOVAPD xmm8,xmm3`); `update_visibility` is scanned to its own end (shape_diff showed the
      next function diverging at +0x120 on 20250805).
- [x] `UI_CLASS_VTABLES` (38 classes, `ui_vt_*`), slots 0..7 in-module corroboration.
- [x] `component_name_offset` (0x38) from the Component dtor's string reset (vtable[1] →
      first call = `component_dtor`, registered for shape_diff).
- [x] `grid_on_update` (slot 7), `grid_find_nearest_valid` (call after `is_child_selectable`
      by shape), `grid_cur_index_offset` 0x168 (entry store == onUpdate read).
- [x] Sweep ALL GREEN on 7 builds, no new misses; shape_diff identical through 0x118 for the
      three bodies + grid_on_update + find_nearest_valid; component_dtor diverges only at
      +0xA0/+0xDA (reads at +0x48..+0x63).

Deviation: `grid_find_nearest_valid` is located by the call shape, not by counting raw `E8`
bytes ("5th direct call" in the design); same function on every build.

Status: Complete (uncommitted — maintainer commits manually)
