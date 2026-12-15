# Context: mod-menu-touch (Step 9)

- Tasks: `.agents/tasks/2026-12-14-touchscreen-native/step09/task-0{1,2,3}-*.code-task.md`
  (code-task-generator 2026-12-15; plan + design Approved). Mode auto, TDD for the hit map and
  the corner timing.
- Build / test: `./scripts/validate_mod_menu.sh`, `./scripts/validate_touch_controls.sh`,
  `cargo check --target x86_64-pc-windows-msvc`, `cargo fmt`, `ONLY=dll ./build.sh`; live via
  `scripts/game_nav/` (SpiceAPI without a password + the debug input file only).

## Files
- `src/mods/mod_menu/layout.rs` (pure) — geometry shared by `render.rs` and the hit map.
- `src/mods/mod_menu/touch_map.rs` (pure) — `hit`, `scroll_for_track_y`, `DragRows`.
- `src/mods/mod_menu/model.rs` — `Navigator::{scroll_to, scroll_by}`; `clamp_after_rebuild`
  keeps a window whose cursor did not move and is inside it.
- `src/mods/mod_menu/render.rs` — constants from `layout`; thumb via `layout::thumb_height`;
  no highlight for a cursor outside the window.
- `src/mods/mod_menu/touch.rs` — `SHAPES`, `toggle_from_touch`, `on_touch`, `reset`.
- `src/mods/mod_menu/{mod,input}.rs` — `ENABLED`, module wiring; `activate_selected` /
  `try_switch_player_side` `pub(super)`.
- `src/mods/touch_controls/corner.rs` (pure) — `CornerHold` (64×64, 1000 ms).
- `src/mods/touch_controls/router.rs` — corner on every event, menu-open routing, toggle
  orphaning, menu calls outside the router lock.

## Facts
- `run_on_render_thread` only enqueues (never inline); input / frame callbacks run with no
  `INPUT_MANAGER` lock held, so `open()` / `close()` are callable from the router's frame
  callback.
- A mod-menu edit can toggle touch-controls → `router::deactivate` takes the router lock: the
  router must not call into the menu while holding it.
- Wheel rows: + = up (earlier rows). Debug `hold` is capped at 10 s (use `down` / `up`).
