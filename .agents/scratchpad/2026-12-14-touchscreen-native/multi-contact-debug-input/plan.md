# Plan: multi-contact-debug-input

Status: Approved 2026-12-14 (as task 01)

Tests (debug_script.rs): parse `touch2` with defaults / explicit MS + STAGGER and every malformed
form (arity, off-canvas, MS / STAGGER limits, `touch touch2`, labels 0 / 10 / x / empty, `touch:1
tap`, off-canvas labelled down); `touch2` schedule (two ids, Down/Down/Up/Up at 0/30/100/130, time
order when STAGGER > MS, next command after the later Up); labelled ids (Down / Down / Move / Up /
Up keep their labels' ids, a later `touch tap` gets a fresh one, `touch:4 up` without a Down is
refused and queues nothing).

Implementation: `Command::{Touch2, Labelled}`, `parse_labelled`, `Scheduler.labels`, explicit-id
`touch_step`, `push` refuses unknown labels; `tap2.sh` (flags `--hold`, `--stagger`).
