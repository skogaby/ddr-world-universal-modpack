# Progress: two-finger-tap-recognition (Step 7b task 01)

- [x] Baseline harness: 181/181.
- [x] Tests first (gesture.rs, 18 new): red — compile errors (no `two_finger_tap`, no `SecondaryBy`).
- [x] `ShapeSet.two_finger_tap`, `TouchEvent::Secondary { at, by: SecondaryBy }`, candidate / pair /
      held-tap state in `Recognizer` → green (198/198, then 199 with the dragged-finger case).
- [x] Song select: both shape sets request it; `on_secondary(by)` — the two-finger tap ignores
      `right_click_back`; probe trace prints the origin.
- [x] `cargo check --target x86_64-pc-windows-msvc` 0 warnings; `cargo fmt`; `ONLY=dll ./build.sh` clean.
- [x] Live (with task 02): see the feature progress.md, "Step 7b — two-finger tap".

## Deviations
- Pairing additionally needs the first finger still down or lifted ≤ 50 ms before the second
  Down (`TWO_FINGER_GAP_MS`), so a fast one-finger double tap (select + commit) never turns into
  back; the grace-0 hold therefore lasts until min(first Down + 150, lift + 50) — with the default
  150 ms grace nothing is ever held.
- Mouse contacts never pair (and are never held).
- `TouchEvent::Secondary` gained `by` (orchestrator-directed own path; design §5.1 shows `{ at }`).
- Open: a first finger claimed by the SMX overlay (priority 0) still pairs — the overlay sees its
  Down (presses the button) and the Cancel, and the router gets the Secondary. Rare (overlay
  buttons are small); left as is.

Status: Complete (uncommitted — maintainer commits manually)
