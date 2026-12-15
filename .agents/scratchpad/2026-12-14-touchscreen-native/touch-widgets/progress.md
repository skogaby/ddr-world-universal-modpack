# Progress: touch-widgets

- [x] Pure `widgets_logic.rs` (specs, hit test, flash, contacts, layout helpers) — TDD, 7 tests.
- [x] `scripts/gen_touch_widget_atlas.py` → `data_mods/touch_controls/touch_widget_atlas.png` +
      generated `widget_atlas.rs` (deterministic: two runs, same bytes).
- [x] `widgets.rs` (topmost emitter order 40, atlas load, flat fallback), router integration,
      `touch_input::set_widget_privacy` (R41).
- **Decision:** labels baked into the atlas, no TextWidget pool (a TextWidget draws in the
  widget layer, below the topmost records the bodies are drawn with — the label would sit under
  its own button; it also spends no finite widget nodes).

Status: Complete (uncommitted — maintainer commits manually)
