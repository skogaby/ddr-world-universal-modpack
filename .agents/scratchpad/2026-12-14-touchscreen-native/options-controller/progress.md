# Progress: options-controller

- [x] `controllers/options.rs` `OptionsOverlay` (forms → row grids via `ui_tree::grid_children`,
      GridSelect + `OptionsRowSelected` + `After{Landed}` MenuPulse for the form's side, drag /
      wheel → MenuSteps UP/DOWN, back = pinpad 7, press highlight, own contact bookkeeping).
- [x] `options_scroll::after_touch_select` (Mods-tab strip highlight after a touch select).
- [x] Song select: `Panels.overlay`, `delegate()` for every event while an overlay is enabled,
      overlay-specific shapes / highlight, reset on overlay change.
- [x] `cargo check` 0 warnings, fmt, `ONLY=dll ./build.sh` clean. Live: deferred to the
      maintainer's v2 playtest.

Status: Complete (uncommitted — maintainer commits manually)
