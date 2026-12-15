# Plan: touch-controls-settings

Status: Approved 2026-12-14 (verified upstream approval — see ../menu-button-producer/context.md)

Tests: defaults (both smx states, explicit values win), read + clamp, wrong types → defaults,
writer emits exactly the 7 DLL keys without a snapshot, rewrite keeps operator and unknown
keys, never invents operator keys, write→read round trip.
Implementation: `src/mods/touch_controls/settings.rs` (`load`, `section_json`), config field.
