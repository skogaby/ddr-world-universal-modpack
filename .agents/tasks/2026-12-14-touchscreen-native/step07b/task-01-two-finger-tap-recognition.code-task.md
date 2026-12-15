# Task: Two-Finger Tap Recognition (R11a) and the Song-Select Back Path

## Description
Recognize a two-finger tap in the pure gesture recognizer
(`src/services/touch_input/gesture.rs`) and emit the existing `TouchEvent::Secondary` at
the midpoint of the two Downs, only while the active controller's `ShapeSet` requests the
new `two_finger_tap` shape. Song select requests it and treats it as back (pinpad 7, same as
a right click) regardless of the mouse-only `right_click_back` setting.

## Background
- Design Amendment 2 (R11a, idea-honing D31, maintainer-directed 2026-12-14): a second
  contact down within 150 ms and 400 canvas px of the first, neither moving beyond the tap
  slop, both lifted within 500 ms of the first Down; both fingers' taps suppressed. Only
  where the controller requests it (song select now, mod menu in plan Step 9).
- Every contact that produced a Down closes with exactly one Tap / DragEnd (+Swipe) / Swipe /
  Cancel (Step 2 rule); the router releases on those. Paired fingers therefore close with a
  Cancel each, then the Secondary follows (it carries no contact).
- Taps already emit when the lift grace expires (default 150 ms touch). A source with grace
  0 would emit the first finger's tap at its lift — before a late second finger could pair.
- The router admits one contact outside versus (`Down (second contact) ignored`), so the
  second finger never reaches a controller; only the Secondary does.
- `SongSelect::on_secondary` returns early when `right_click_back()` is false.

## Reference Documentation
**Required:**
- Design: .agents/planning/2026-12-14-touchscreen-native/design/detailed-design.md (R11, R11a, R12, §5.3)

**Additional References (if relevant to this task):**
- .agents/planning/2026-12-14-touchscreen-native/idea-honing.md (D31)
- .agents/planning/2026-12-14-touchscreen-native/progress.md (Step 2 closing rule, Step 6 right click)

**Note:** Read any document listed above before beginning implementation.

## Technical Requirements
1. `ShapeSet.two_finger_tap: bool`; `TAP_ONLY` has it false; every literal updated.
2. Pairing only for Touch / Pen contacts (one mouse pointer cannot make two contacts).
3. A candidate = a Touch/Pen Down with no other tracked contact; the next Down pairs when it
   is within 150 ms and 400 px of the candidate's Down and the candidate is still in its tap
   phase (Pressed, not moved / long-pressed).
4. Paired tracks: no LongPress / DragStart / Drag / Tap; leaving the slop, a third Down, a
   raw cancel or a lift after the 500 ms deadline kills the pair; each paired contact closes
   with exactly one Cancel; the Secondary (midpoint) follows the last close only when the
   pair survived and the shape is still requested.
5. Hold: when requested and the candidate's tap would emit before pairing is impossible
   (grace shorter than the pairing window), hold the Tap until the window closes; flush it
   before an unrelated Down. Single taps elsewhere (shape not requested) are unaffected.
6. `TouchEvent::Secondary` gains a field telling a right click from a two-finger tap;
   song select's back path for the two-finger tap ignores `right_click_back`.
7. Keep the recognizer pure and `crate::`-free; tests in its `#[cfg(test)]` module.

## Dependencies
- `src/services/touch_input/contacts.rs` (contact events, grace per source)
- `src/mods/touch_controls/controllers/song_select.rs`, `src/services/touch_input/probe.rs` (trace format)

## Implementation Approach
1. Tests first in `gesture.rs` (pairing window, distance, movement, late lift, third
   contact, grace interplay incl. grace 0 hold, tap suppression, not emitted unrequested,
   mouse never pairs, one close per contact).
2. Add the candidate / pair / held-tap state to `Recognizer`; hook Down / moved / Lift /
   ended / Cancel / tick / cancel_all.
3. Song select: request the shape in both shape sets; split `on_secondary` by origin.

## Acceptance Criteria

1. **Two-finger tap → Secondary**
   - Given song-select shapes (two_finger_tap requested) and the default 150 ms grace
   - When two touch contacts go down 30 ms apart, 200 px apart, and lift within 500 ms
   - Then each contact closes with one Cancel, no Tap, and one Secondary at the midpoint follows

2. **Disqualifiers cancel both**
   - Given a paired two-finger contact
   - When one finger moves beyond the slop, a third finger lands, or a finger lifts after 500 ms
   - Then both close with Cancel and no Secondary and no Tap is emitted

3. **Non-pairs stay ordinary**
   - Given a first contact
   - When the second lands after 150 ms or farther than 400 px
   - Then the first behaves as a single contact (its Tap is emitted)

4. **Grace 0 hold**
   - Given touch grace 0 and the shape requested
   - When a single tap lifts after 40 ms
   - Then its Tap is emitted only when the 150 ms window has closed (or at once when not requested)

5. **Unrequested**
   - Given TAP_ONLY shapes
   - When the same two-finger trace is fed
   - Then no Secondary is emitted

6. **Song select back**
   - Given song select with `right_click_back` off
   - When a two-finger tap Secondary arrives over the music window
   - Then pinpad 7 is pulsed (a right click is still ignored)

## Metadata
- **Complexity**: Medium
- **Labels**: touch-controls, gesture, R11a
- **Required Skills**: Rust, state machines
- **Generated By**: code-task-generator 2026-12-14
