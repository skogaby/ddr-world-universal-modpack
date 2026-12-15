# Progress: difficulty-motion

- [x] Pure: `song_select_panels::{slot_step, side_list_area}`, `DifficultyTargets::{move_to,
      target_slot}`; `song_select_logic::{Surface, surface_at}`; tests (stepping / pitch /
      clamping / other side excluded, drag + flick through `WheelMotion`, re-aim keeps the
      in-flight press and drops the focus, R25 tap on current still readies).
- [x] Controller: per-side `WheelMotion` + virtual slot; drag / flick / wheel over the side's
      list; human sides only; horizontal wheel ignored.
- [x] Live: drag 2 pitches down → Challenge → Difficult; flick up → stops at Challenge; wheel
      +1 → Expert.

Status: Complete (uncommitted — maintainer commits manually)
