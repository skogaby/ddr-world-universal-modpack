# Plan: smx-overlay-consumer

Status: Approved 2026-12-14 (verified upstream approval)

## Tests (live, Mac)
- Visibility toggle: two clicks → "P1 overlay hidden" then "shown", one each.
- INSERT CARD → card scan → LANGUAGE_SELECT; START → EAM_ENTRY; pinpad 1-3-3-7 → profile;
  START ×3 (one 1 s hold) → payment; Down / Up move the payment cursor.
- Clicks off the overlay are "unclaimed"; trace redacted in scene 19.

## Implementation
- touch.rs: consumer fn (Down → hit-test → Claimed; Tap/DragEnd/Swipe/Cancel → release by
  contact with a hold count); activate/deactivate/set_debounce_ms over touch_input.
- mod.rs: drop `touch_probe`, frame callback = `overlay::tick` only.
