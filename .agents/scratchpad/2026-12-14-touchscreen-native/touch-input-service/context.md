# Context: touch-input-service

Task: `.agents/tasks/2026-12-14-touchscreen-native/step02/task-03-touch-input-service.code-task.md`
Approval provenance: as in `../raw-queue-and-contact-ends/context.md`.

## Build / test
- `cargo check --target x86_64-pc-windows-msvc`, `ONLY=dll ./build.sh`, `ONLY=dll ./build_win7.sh`
  (repo root). Engine/Win32-facing: no harness; validated live on the Mac (CrossOver) together
  with task-04 — see the feature `progress.md` Deploy & test log.

## Files
- New: `src/services/touch_input/capture.rs` (subclass, discovery, close path, source policy, R7,
  R8, queue push), `src/services/touch_input/probe.rs` (the former
  `src/mods/smx_hardware/touch_probe.rs`), `src/services/touch_input/mod.rs` (API, registry,
  drain, dispatch).
- `Cargo.toml`: `Win32_UI_Input_KeyboardAndMouse` feature (`SetCapture` / `ReleaseCapture`,
  both Win7-safe static imports).

## Interpretation / assumptions
- Probe lives in its own file `probe.rs` (design table puts it in capture.rs) — readability; no
  interface impact.
- `log_input`: default off; `DDR_TOUCH_PROBE=1` (any value but empty/"0") turns it on until
  Step 3's `touch_controls.log_input` calls `set_log_input`. (The old probe was on by default with
  `=0` to silence; the design makes it opt-in.)
- Activation (R8): "foreground" = the foreground window belongs to this process (a fullscreen
  D3DProxyWindow popup or the console must not count as "another window"); plus 250 ms after
  WM_ACTIVATE (non-inactive) / WM_SETFOCUS. Applied to the right button too (a back-click that
  activated the window must not act).
- Mouse moves are queued only while the left button is down; every device-mouse move updates the
  cursor atomics (R38).
- Pointer UPDATE without INCONTACT (pen hover) is consumed but queues nothing; UP with CANCELED →
  Cancel; WM_POINTERCAPTURECHANGED → Cancel (forwarded).
- `WM_LBUTTONDBLCLK` = Down (CS_DBLCLKS windows).
- Dispatch: a Claimed Down routes the contact's later events only to its claimer; other events
  walk the priority list until Claimed. Owners are dropped after the batch so a Swipe after a
  DragEnd still reaches the owner. `cancel_all` is deferred (atomic) and runs at the next drain or
  right after the current dispatch, dropping the rest of that batch; owners still holding a
  contact then get a synthetic Cancel.
- Canvas map rebuilt at most every 200 ms while raw events flow; cached for the window-thread
  trace (try_lock) and `cursor_state`.
- `GetPointerInfo` (listed in the design) is not needed: the pointer message's lParam carries the
  screen point; only `GetPointerType` / `SetWindowFeedbackSetting` are resolved dynamically.
- No scene-change auto-cancel inside touch_input in Step 2 (the router calls `cancel_all` in
  Step 3; the SMX overlay never wanted scene cancels).
