# Plan: present-mode-publish

Status: Approved 2026-12-14 (verified upstream approval)

- `letterbox.rs`: `LAST_MODE` atomic written on every detour call; `effective_present()`.
- `mod.rs`: `pub fn present_mode() -> PresentMode` (the design's accessor name).
- No pure logic worth a harness leg (a 3-way match over atomics); verified by `cargo check` and
  the live Linear mapping.
