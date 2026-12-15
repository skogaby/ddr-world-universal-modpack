# Task: SMX-Complete Touch Pad (R92)

## Description
Each side's touch pad is the SMX overlay's full button set: HIDE OVERLAY (hides that side's pad,
like the corner hold), INSERT CARD (only with a card id), the pinpad, CLEAR / CANCEL during PIN
entry only — every button in SMX style and opacity, with no gaps in any configuration.

## Background
`smx_hardware::overlay_model` stacks HIDE OVERLAY (cy 35), INSERT CARD (cy 75) and the pinpad
(first row cy 115) on one column, keeping the pinpad fixed even without a card (a gap). The SMX
atlas (`gen_smx_overlay_atlas.py`) has `util_card` / `util_hide` / `util_pressed` but no CLEAR /
CANCEL; its first shelf has 252 × 128 px of free space.

## Reference Documentation
**Required:**
- Design §2.14 R92 (+ R70 / R80); `idea-honing.md` D49 / D50

## Technical Requirements
1. Generator: `util_clear` / `util_cancel` cells (same `utility_button`) placed in free atlas
   space — atlas size and every existing cell / UV unchanged; regenerate PNG + `overlay_atlas.rs`.
2. `pad_logic`: `PadKey::Hide` (+ `PadAction::Hide`), layout = HIDE at the SMX toggle rect,
   INSERT CARD at the SMX card rect when present, pinpad at the SMX rects with a card, moved up
   one slot without; CLEAR / CANCEL card-sized, stacked one gap below the pinpad.
3. `widgets_logic::SmxCell::{Hide, Clear, Cancel}` drawn from the SMX atlas at SMX opacity;
   touch-atlas fallback with labels.
4. `pad.rs`: HIDE → `PadState::toggle(side)`.

## Acceptance Criteria
1. Every configuration (card / no card × PIN / not × arrows): contiguous column, the gap between
   consecutive buttons = the SMX stack gap, no overlaps, on its half of the canvas.
2. With a card and no PIN step the keys are exactly the SMX overlay's rects.
3. HIDE hides that side's pad.

## Metadata
- **Complexity**: Medium
- **Labels**: touch, pad, art
- **Required Skills**: Rust, Python (PIL)
