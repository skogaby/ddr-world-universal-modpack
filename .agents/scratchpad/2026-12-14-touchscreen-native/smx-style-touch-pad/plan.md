# Plan: SMX-style touch pad (R80) + operator cluster (R84)

Status: Approved 2026-12-15 (maintainer-directed Amendment 5; breakdown approved in the request)

## Test scenarios (`validate_touch_controls.sh`)
- `pad_logic`: every digit / 00 / blank / card rect equals the SMX model's rect at 50/100/125/150 %
  (13 per side); 30 px keys, 120×30 card; keys per state (12 base, card, PIN CLEAR/CANCEL with or
  without card, +5 arrows); the keypad never moves on a PIN step; CLEAR/CANCEL one stack gap
  below the pinpad, card-sized, on the column, at 1.0 and 1.5; shuffle keeps the ten cells, 00 and
  blank fixed; no overlaps / own half / on canvas (pin+arrows to 140 %); the 44 px diamond cell ×
  `DIAMOND_DRAW_SCALE` = the SMX 50 px diamond.
- `widgets_logic`: SMX cells fall back to touch bodies; `any_smx`; `diamond_corners`.
- `operator_logic`: clusters = the SMX menu buttons at 0.5/1/1.5 (centres too), P1 left / P2
  right, no overlaps; SD crop shifts each cluster in with its shape kept, too-narrow → none; ids
  per side; declared art / labels / sides, centres hit their own widget; Enter pacing.

## Implementation
`touch_controls::smx_layout` = `pub use smx_hardware::overlay_model` (harness mounts the file);
`pad_logic::layout` / `smx_button_rect` over `build_buttons`; `Body::Smx(SmxCell)` + second
`AtlasSlot` in `widgets.rs` (loaded once a SMX cell is published; SMX opacity); `pad.rs` art +
`smx_look()` (live overlay scale/opacity when `smx_hardware::overlay::is_enabled()`, else the
config section's); `operator_logic` / `operator.rs` on the SMX cluster; router passes the scale.
