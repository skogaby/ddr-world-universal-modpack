//! "Are we in a battle?" — one answer for every mod.
//!
//! A battle session begins when the matching screen opens and ends when the game
//! enters any scene outside the battle chain. That covers the ordinary end after
//! total results and every way the game falls back to normal play (nobody found,
//! opponent lost), as well as the operator menu. It doesn't matter whether the
//! opponent is on the LAN or online.
//!
//! [`init`] registers its scene callback before any mod does, so that a mod's own
//! scene callback already sees the new answer. Subscribers of [`on_change`] run on
//! the game thread, inside the scene change.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use crate::log_info;
use crate::services::scene_manager;
use crate::types::scenes::battle;

static IN_BATTLE: AtomicBool = AtomicBool::new(false);
static SUBSCRIBERS: Mutex<Vec<fn(bool)>> = Mutex::new(Vec::new());

pub fn init() {
    scene_manager::on_scene_change(Box::new(|_, next| {
        let now = battle::is_battle(next);
        if IN_BATTLE.swap(now, Ordering::AcqRel) != now {
            log_info!("BattleSession: {}", if now { "begins" } else { "ends" });
            let subscribers = SUBSCRIBERS.lock().map(|s| s.clone()).unwrap_or_default();
            for subscriber in subscribers {
                let _ = std::panic::catch_unwind(|| subscriber(now));
            }
        }
    }));
}

pub fn in_battle() -> bool {
    IN_BATTLE.load(Ordering::Acquire)
}

/// Be told when a battle session begins (`true`) and ends. For good.
pub fn on_change(subscriber: fn(bool)) {
    if let Ok(mut subscribers) = SUBSCRIBERS.lock() {
        if !subscribers.contains(&subscriber) {
            subscribers.push(subscriber);
        }
    }
}
