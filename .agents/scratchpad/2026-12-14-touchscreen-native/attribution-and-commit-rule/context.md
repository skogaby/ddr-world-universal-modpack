# Context: attribution-and-commit-rule

Task: `.agents/tasks/2026-12-14-touchscreen-native/step01/task-04-attribution-and-commit-rule.code-task.md`
Approval provenance and commands: as in `../canvas-coordinate-mapping/context.md`.

## Requirements
Design §4.3 attribution.rs / focus.rs, §5.2 `TapIntent`, R14, R32, R44.

## Interpretation / assumptions
- Attribution returns `Option<usize>`: `None` when the rule lands on the bot's phantom side
  (incl. a touched element owned by the bot side) or an invalid side.
- `admit_contact(versus, live_halves, x)` is the R14 primary-contact rule; the router tracks
  which halves hold a live primary contact.
- `FocusTracker<K>::on_tap(ItemTap { item, is_current, money, down_ms }, now_ms)` extends the
  design's `on_tap(item, now)`: the "game's current selection" and money flags come from the
  controller, and `down_ms` (router-observed Down time) enforces "the second tap must begin
  after the lift grace" without changing `TouchEvent::Tap` — a tap whose Down preceded the
  previous Tap's delivery (= its lift + grace) never commits.
- The 400 ms window runs from `focus_applied`; an un-applied (in-flight) focus commits until
  the controller applies or clears it.
