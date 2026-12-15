# Progress: SMX-complete touch pad (R92)
- [x] `gen_smx_overlay_atlas.py`: `util_clear` / `util_cancel` placed in free atlas space
      (`place_free`); atlas 512×804 unchanged, every earlier cell / UV identical (pixel diff only
      inside previously transparent space). `gen_touch_widget_atlas.py`: `LABEL_HIDE` appended.
- [x] TDD `pad_logic`: `PadKey::Hide` / `PadAction::Hide`, column = HIDE, [CARD], pinpad (moved up
      into the card slot without a card), [CLEAR, CANCEL]; no-gap test over card × PIN × scale
      (+2 tests, existing ones updated).
- [x] `SmxCell::{Hide, Clear, Cancel}` from the SMX atlas at the SMX opacity; HIDE → toggle.
- [x] Live 2026-12-15: with a card id HIDE OVERLAY / INSERT CARD / pinpad as the SMX overlay;
      HIDE → "touch pad P1 off"; without a card the pinpad sits right below HIDE OVERLAY.
- Not live: PIN-step CLEAR / CANCEL (needs an e-amusement login).
Status: Complete (uncommitted — maintainer commits manually)
