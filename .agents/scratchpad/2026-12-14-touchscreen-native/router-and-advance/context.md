# Context: router-and-advance

Task: `.agents/tasks/2026-12-14-touchscreen-native/step03/task-03-router-and-advance.code-task.md`
Approval provenance: as in `../menu-button-producer/context.md`.

## Build / test
- Pure: `./scripts/validate_touch_controls.sh` (mounts `src/mods/touch_controls/gates.rs`).
- DLL: `cargo check --target x86_64-pc-windows-msvc`, `cargo fmt`, `ONLY=dll ./build.sh`.
- Live: see `../mac-click-scripts/`.

## Files
- New: `src/mods/touch_controls/{router,actuation,gates}.rs`, `controllers/{mod,advance}.rs`;
  `mod.rs` rewritten as the Mod impl.
- Changed: `src/lib.rs` (registration after smx_hardware), `src/mods/mod_trait.rs`
  (`DEFAULT_OFF_MODS`), `src/mods/smx_hardware/touch.rs` (param ownership, debounce mirror),
  `src/services/touch_input/mod.rs` (`env_log_input`).

## Decisions handed over from Step 2 (resolved)
1. Scene changes → router-local orphaning: epoch bump + controller/queue/contact reset +
   `input_manager::clear_menu_requests`; no `touch_input::cancel_all` (SMX-claimed contacts
   survive — observed live: an overlay START whose Tap arrived after the scene change released
   normally).
2. `GestureParams`: touch-controls owns them while enabled (applied at enable whatever the
   enable order; smx `activate` skips its own params while owned; `reapply_params` on disable).
   SMX "Touch Debounce" still sets the shared grace and mirrors into
   `touch_controls.lift_grace_ms` (persisted) while owned.
3. `log_input` key → `set_log_input(key || DDR_TOUCH_PROBE)`; disable → env only.

## Interpretation
- `is_active` = enabled with `input_manager` available (the capture installs lazily when the
  window appears; menu injection lazily at the first IO frame — `menu_injection_state()`).
- Advance: one START per side in flight and ≥ 500 ms apart (double clicks / flutter never skip
  the next screen).
- Rows for later-step features (feedback, cursor, right-click back, gameplay gestures) exist
  and persist; they act from their steps on.
- `Controller::highlight` omitted until a canvas rect type exists (Step 4 `ui_tree::Rect` /
  Step 10 feedback); `WidgetList`/`WidgetId` are placeholders for Step 15.
