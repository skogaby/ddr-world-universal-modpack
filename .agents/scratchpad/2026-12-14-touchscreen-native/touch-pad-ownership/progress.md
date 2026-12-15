# Progress: touch-controls owns the pad model, atlas and settings (R100 part 1)
- [x] `git mv` overlay_model.rs → `touch_controls/pad_model.rs` (hit test / press bits dropped,
      layout untouched), overlay_atlas.rs → `pad_atlas.rs`, `gen_smx_overlay_atlas.py` →
      `gen_touch_pad_atlas.py`, PNG → `data_mods/touch_controls/touch_pad_atlas.png`; regenerated:
      sha1 f0568524… identical to the old PNG; stem `touch_pad_atlas`.
- [x] TDD `settings.rs`: DLL keys + `pad_scale` / `pad_opacity` / `pad_arrows` (11),
      `SmxLegacy` + `load_migrating` (absent pad / grace keys from `overlay_scale` /
      `overlay_opacity` / `touch_debounce_ms`, clamped), `migrates` (one-time write at enable).
- [x] Rows Pad Scale / Pad Opacity / Pad Arrows (live via `pad::set_look`; also the operator
      clusters); `PadConfig` = shuffle + cards; card ids keep the `smx_hardware` fallback.
- [x] Harness: `pad_model.rs` mounted with the policy files; touch 458/458.
- [x] Live: migration log + section written (pad_scale 90, pad_opacity 75, lift grace kept 100);
      pad at 90 % with INSERT CARD from `smx_hardware.p1card` → card scan → LANGUAGE_SELECT;
      rows present; Pad Arrows ON from the menu → arrows drawn at once, persisted.
Status: Complete (uncommitted — maintainer commits manually)
