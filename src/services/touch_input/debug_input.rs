//! The debug synthetic contact source (maintainer constraint 2026-12-14:
//! automated tests must never take over the real mouse or the window
//! focus; replaces design R39's real-event scripts — the design's D18
//! fallback).
//!
//! OFF unless the `touch_controls` section's operator-only
//! `debug_input_file` key is true ([`set_enabled`]) or the environment has
//! `DDR_TOUCH_DEBUG_INPUT=1`. When on, the frame pump checks at most every
//! [`POLL_MS`] for `touch_debug_input.txt` in the game's working directory.
//! It claims the file by renaming it (writers create the name with a hard
//! link, so a command written meanwhile lands in a new file and is never
//! lost), reads every line, deletes it and queues the commands
//! ([`debug_script`]). Due steps become ordinary `RawEvent`s (activation
//! false, the real clock) whose client pixels come from the current
//! `CanvasMap` inverted ([`CanvasMap::unmap`]), so they flow through the
//! same mapping, contact tracking, lift grace and gesture recognition as
//! real input — the window-message policy (MI_WP filter, foreground /
//! activation rule, capture) is the only part they skip. Synthetic steps
//! also drive the software cursor state (`cursor_state`) like real input: a
//! Mouse step (incl. a `move` with no button down, which the contact tracker
//! ignores) moves it, a touch step marks touch as the latest input.
//!
//! One INFO line per command (`redacted` while [`super::redacted`]), one
//! WARN per malformed line. Game thread only; no threads, no sockets.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use crate::{log_info, log_warn};

use super::contacts::{RawEvent, RawKind};
use super::coords::CanvasMap;
use super::debug_script::{parse_line, Scheduler, Step, StepKind};

/// The command file, relative to the game's working directory.
pub const COMMAND_FILE: &str = "touch_debug_input.txt";
/// The claimed copy being read.
const CLAIMED_FILE: &str = "touch_debug_input.txt.reading";
/// How often the file is looked for.
pub const POLL_MS: u64 = 100;
/// Lines read per poll.
const MAX_LINES: usize = 256;

static ENABLED: AtomicBool = AtomicBool::new(false);
static ENV_READ: AtomicBool = AtomicBool::new(false);
static ENV_ON: AtomicBool = AtomicBool::new(false);
static NO_MAP_WARNED: AtomicBool = AtomicBool::new(false);

struct State {
    last_poll_ms: u64,
    scheduler: Scheduler,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

/// `DDR_TOUCH_DEBUG_INPUT` is set (non-empty, not `0`).
pub fn env_enabled() -> bool {
    if !ENV_READ.swap(true, Ordering::AcqRel) {
        let on = matches!(
            std::env::var("DDR_TOUCH_DEBUG_INPUT").as_deref(),
            Ok(v) if v != "0" && !v.is_empty()
        );
        ENV_ON.store(on, Ordering::Release);
    }
    ENV_ON.load(Ordering::Acquire)
}

/// Switch the source on/off (the config key; the environment variable
/// keeps it on regardless).
pub fn set_enabled(on: bool) {
    let on = on || env_enabled();
    let was = ENABLED.swap(on, Ordering::AcqRel);
    if on && !was {
        // A file left from an earlier run must not replay now.
        let _ = std::fs::remove_file(COMMAND_FILE);
        let _ = std::fs::remove_file(CLAIMED_FILE);
        log_info!(
            "TouchInput: debug input source ON (commands from {} in the game directory)",
            COMMAND_FILE
        );
    } else if !on && was {
        if let Ok(mut s) = STATE.lock() {
            *s = None;
        }
        log_info!("TouchInput: debug input source off");
    }
}

pub fn enabled() -> bool {
    ENABLED.load(Ordering::Acquire)
}

/// Read and claim the command file (game thread; at most every POLL_MS).
fn read_commands(state: &mut State, now: u64) {
    if !std::path::Path::new(COMMAND_FILE).exists() {
        return;
    }
    if std::fs::rename(COMMAND_FILE, CLAIMED_FILE).is_err() {
        return;
    }
    let text = std::fs::read(CLAIMED_FILE)
        .map(|b| String::from_utf8_lossy(&b).into_owned())
        .unwrap_or_default();
    let _ = std::fs::remove_file(CLAIMED_FILE);
    for (n, line) in text.lines().take(MAX_LINES).enumerate() {
        match parse_line(line) {
            Ok(None) => {}
            Ok(Some(cmd)) => match state.scheduler.push(&cmd, now) {
                Ok(()) => {
                    if super::redacted() {
                        log_info!("TouchInput: debug input command redacted");
                    } else {
                        log_info!("TouchInput: debug input {:?}", cmd);
                    }
                }
                Err(e) => log_warn!("TouchInput: debug input line {} dropped: {}", n + 1, e),
            },
            Err(e) => {
                if super::redacted() {
                    log_warn!(
                        "TouchInput: debug input line {} malformed (redacted)",
                        n + 1
                    );
                } else {
                    log_warn!(
                        "TouchInput: debug input line {} malformed: {} ({:?})",
                        n + 1,
                        e,
                        line
                    );
                }
            }
        }
    }
}

fn raw_of(step: &Step, map: &CanvasMap, now: u64) -> RawEvent {
    let kind = match step.kind {
        StepKind::Down => RawKind::Down,
        StepKind::Move => RawKind::Move,
        StepKind::Up => RawKind::Up,
        StepKind::Wheel { delta, horizontal } => RawKind::Wheel { delta, horizontal },
        StepKind::Secondary => RawKind::Secondary,
    };
    RawEvent {
        source: step.source,
        id: step.id,
        kind,
        client: map.unmap(step.at),
        qpc_ms: now,
        activation: false,
    }
}

/// Per frame (game thread, from the drain): poll the file when due and
/// append the steps due by `now` to `out`.
pub(super) fn poll(now: u64, map: Option<CanvasMap>, out: &mut Vec<RawEvent>) {
    if !enabled() {
        return;
    }
    let Ok(mut guard) = STATE.lock() else {
        return;
    };
    let state = guard.get_or_insert_with(|| State {
        last_poll_ms: 0,
        scheduler: Scheduler::new(),
    });
    if now.saturating_sub(state.last_poll_ms) >= POLL_MS {
        state.last_poll_ms = now;
        read_commands(state, now);
    }
    if state.scheduler.is_empty() {
        return;
    }
    let mut due = Vec::new();
    state.scheduler.take_due(now, &mut due);
    if due.is_empty() {
        return;
    }
    let Some(map) = map else {
        if !NO_MAP_WARNED.swap(true, Ordering::Relaxed) {
            log_warn!("TouchInput: debug input steps dropped -- no window geometry yet");
        }
        return;
    };
    for step in &due {
        let raw = raw_of(step, &map, now);
        super::capture::note_synthetic(raw.source, raw.client);
        out.push(raw);
    }
}
