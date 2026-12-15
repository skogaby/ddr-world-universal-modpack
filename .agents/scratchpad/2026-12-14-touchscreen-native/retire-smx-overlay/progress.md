# Progress: retire the SMX touch overlay (R100 part 2)
- [x] Deleted `smx_hardware/{overlay,touch}.rs`; rows Opacity / Scale / Touch Debounce gone;
      `pinpad_visible`, `owns_gesture_params`, `on_shared_grace_changed`, `reapply_params` gone.
- [x] `smx_hardware` writer: p1card, p2card, pad_style, output_lights, output_cabinet_lights,
      force_gold_cabinet; `SmxHardwareConfig.overlay_enabled` removed (ignored); the three
      migration fields kept for touch-controls. Shipped `mod-config.json` lost the three overlay
      keys (the updater merge is additive — existing installs keep theirs).
- [x] `input_inject`: panels only; `input_manager::inject_slot` = 4 panel slots; the menu /
      pinpad provider reads removed (producer APIs and card episodes unchanged).
- [x] `smx_hardware` registers a never-claiming `touch_input` consumer (i32::MAX) so the
      subclass + close / force-exit path stays while it runs.
- [x] README, `docs/smx_hardware_research.md`, module docs (touch_input, overlay_draw,
      input_manager, menu_pacing, router, feedback, diagnostics, …).
- [x] Updater: `plan.rs` prunes a file the previous manifest installed and the new release
      lacks (when unchanged) and removes emptied `data_mods/` dirs, so
      `data_mods/smx_hardware/smx_overlay_atlas.png` goes on update.
- [x] Live: no SMX overlay drawn, SmxHardware enabled, no new WARN / panic / crash entry.
Status: Complete (uncommitted — maintainer commits manually)
