# Plan: wheel-math

Status: Approved 2026-12-14 (upstream plan + design approved; auto mode)

## Test scenarios (fail without the implementation — the module does not exist yet)
- `nearest_column_in_the_next_row`: 3×3 card grid (134×190, x 439/573/707, tops 280/470/660),
  current = middle-row column 3 → later step = next row column 3, pitch 190; earlier = row
  above column 3.
- `header_rows_are_full_width`: current Back (402×74 at top 280), next row cards → middle
  card (nearest centre 640); from a card up to the header → header.
- `fillers_never_form_a_row`: Back 74, SpaceCard 7 (non-selectable), Filter 32: later step
  from Back = Filter, pitch 81; a zero-height selectable item is ignored too.
- `ring_wrap_by_geometry`: index 0 current, last items placed above → earlier step targets
  the ring's last row (index 1492).
- `no_row_beyond_the_end`: last row current, later step → None; unknown current → None.
- `tie_prefers_the_lower_index`.
- `fling_schedule_*`: 6000 / 800 → 10 steps at 0, 60, 135, 229 … ms; 800 → 1 step;
  < 800 → None; direction from the sign of vy.
- `motion_drag_*`: travel of −2.5 pitches → +1, +1, then nothing; reversal reduces; drag end
  drops the remainder; no adjacent row drops travel.
- `motion_wheel_*`: rows +3 → three −1 steps; reversal replaces; bounded.
- `motion_fling_*`: fling waits for drag travel, then steps at its schedule; stops at the end
  of the list; `cancel` stops everything; a wheel cancels a fling.

## Implementation shape
`RowItem { index, rect, selectable }`, `RowStep { index, pitch }`, `plan_step`; `Fling`
(start / due / advance) + `fling_schedule` helper; `WheelMotion` with `drag_start`, `drag`,
`drag_end`, `wheel`, `cancel`, `is_idle`, `next(now, plan)` generic over the step payload.
