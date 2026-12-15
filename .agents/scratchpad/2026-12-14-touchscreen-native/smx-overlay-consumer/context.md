# Context: smx-overlay-consumer

Task: `.agents/tasks/2026-12-14-touchscreen-native/step02/task-04-smx-overlay-consumer.code-task.md`
Approval provenance: as in `../raw-queue-and-contact-ends/context.md`.

## Build / test
- Gate as in `../touch-input-service/context.md`; live on the Mac install (`$DDR_WORLD_INSTALL`,
  CrossOver, windowed 1800×1006 client, present mode Linear), `smx-hardware` enabled in a
  temporary mod-config (restored from `mod-config.json.bak-pre-touch` afterwards).

## Interpretation
- The deferred-release table (`PENDING_RELEASES`) is replaced by the shared lift grace: a contact's
  closing event arrives one grace after the lift, a flutter re-press re-attaches (same source,
  ≤ 40 px) so the HELD bit never clears. A button held by two contacts is released by the last
  (replaces the old "re-press cancels the pending release" per button).
- `activate` also sets `mouse_is_touchscreen = true` — the R3 default with smx-hardware enabled —
  so the debounce still applies to touch delivered as mouse (Wine / mouse-mode frames), as the old
  per-button debounce did. Step 3's `touch_controls` config takes ownership of both knobs.
- `overlay::clock_ms` (only the old debounce used it) removed.
