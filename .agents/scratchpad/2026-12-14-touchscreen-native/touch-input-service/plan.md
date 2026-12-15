# Plan: touch-input-service

Status: Approved 2026-12-14 (verified upstream approval)

## Tests
- Pure pieces (queue, contact ends) are harness-tested in task-01. The service is Win32/engine
  glue with no harness (AGENTS.md); acceptance is live:
  1. installs on first consumer (log "game window subclassed … touch via …");
  2. claim routing (SMX Down "-> consumer #1", unclaimed clicks "-> unclaimed");
  3. close path ("close requested (msg=…)" + transport shutdown + process exit);
  4. redaction in scene 19 (trace lines "redacted").
- Build gates: cargo check (0 warnings), release build, Win7 build + import table without
  `GetPointerType` / `SetWindowFeedbackSetting`.

## Implementation
- capture.rs: verbatim discovery/subclass/close path; classification via `contacts::classify`;
  `RawQueue` behind a Mutex (reserved at install); atomics for mouse/cursor/activation.
- mod.rs: registry (sorted by priority), lazy frame callback, Engine {Recognizer, map}, OWNERS,
  PENDING_CANCEL, scene mirror atomic, `log_input`.
- probe.rs: port of the old probe; canvas coords via the cached map; gesture trace.
