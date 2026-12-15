# Progress: touch-input-service

- [x] capture.rs (moved discovery/subclass/close path; R6 source policy; R7; R8; queue push)
- [x] probe.rs (ported probe behind `log_input`; canvas coords; dispatched-event trace; redaction)
- [x] mod.rs (API, registry, per-frame drain, claim dispatch, deferred cancel, scene mirror)
- [x] `cargo check` 0 warnings (unused re-exports trimmed); `cargo fmt`; `ONLY=dll ./build.sh` clean
- [x] `ONLY=dll ./build_win7.sh` clean; Win7 DLL user32 imports: GetForegroundWindow,
      GetMessageExtraInfo, RegisterTouchWindow, ReleaseCapture, SetCapture (all Win7);
      GetPointerType / SetWindowFeedbackSetting resolved at runtime only
- [x] Live (with task-04): install, routing, wheel, secondary, drag→Cancel, redaction, close path

## Deviations
- Probe in `probe.rs` rather than inside capture.rs; `log_input` via `DDR_TOUCH_PROBE=1` until
  Step 3 (see context.md).

Status: Complete (uncommitted — maintainer commits manually)
