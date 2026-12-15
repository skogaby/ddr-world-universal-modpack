# Plan: mod-menu value affordances
Status: Approved 2026-12-15 (maintainer-directed Amendment 5)
Tests (`touch_map`): constants, zone split 640 / 796 / 1136, glyph columns inside their zones,
row tap table (bool anywhere, arrows step scalar / enum, enum text next, scalar text select,
action value side), existing hit tests re-expressed in the new zones. Impl: layout constants,
`Zone` / `RowClass` / `RowTap`, `touch.rs` via `row_tap`, render: centred values + 2 arrow
widgets (allocate / destroy / raise / hide / refresh).
