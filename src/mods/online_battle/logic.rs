//! What the player is told, and when START gives a search up — pure
//! (`scripts/validate_online_battle.sh`).

use std::time::Duration;

/// The START that opened the matching screen must not close it.
pub const CANCEL_AFTER: Duration = Duration::from_secs(2);

/// The line on the matching screen while an opponent is looked for.
pub fn search_text(room: &str) -> String {
    if room.is_empty() {
        "SEARCHING - PUBLIC\nSTART: CANCEL".into()
    } else {
        format!("SEARCHING - ROOM {room}\nSTART: CANCEL")
    }
}

/// Whether START on the matching screen cancels.
pub fn start_cancels(on_screen_for: Duration, searching: bool) -> bool {
    searching && on_screen_for >= CANCEL_AFTER
}

/// Tells once that somebody waits, for as long as somebody does.
#[derive(Debug, Default)]
pub struct WaitingNotice {
    told: [bool; 3],
}

impl WaitingNotice {
    pub const fn new() -> Self {
        WaitingNotice { told: [false; 3] }
    }

    /// `waiting`: how many others wait, by style. `listening`: whether now is a
    /// moment to say it; if not, it's said later.
    pub fn update(&mut self, waiting: [u32; 3], listening: bool) -> Option<String> {
        const STYLES: [&str; 3] = ["SINGLE", "DOUBLE", "DUO"];
        let mut news = false;
        for (told, count) in self.told.iter_mut().zip(waiting) {
            if count == 0 {
                *told = false;
            } else if listening && !*told {
                *told = true;
                news = true;
            }
        }
        if !news {
            return None;
        }
        let styles: Vec<&str> = STYLES
            .into_iter()
            .zip(waiting)
            .filter(|(_, count)| *count > 0)
            .map(|(style, _)| style)
            .collect();
        Some(format!("OPPONENT WAITING - BATTLE {}", styles.join(" / ")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_search_names_its_queue() {
        assert_eq!(search_text(""), "SEARCHING - PUBLIC\nSTART: CANCEL");
        assert_eq!(search_text("0042"), "SEARCHING - ROOM 0042\nSTART: CANCEL");
    }

    #[test]
    fn start_cancels_a_search_after_a_moment() {
        assert!(!start_cancels(Duration::from_millis(1999), true));
        assert!(start_cancels(CANCEL_AFTER, true));
        assert!(!start_cancels(Duration::from_secs(30), false));
    }

    #[test]
    fn waiting_is_told_once() {
        let mut notice = WaitingNotice::default();
        assert_eq!(notice.update([0, 0, 0], true), None);
        assert_eq!(notice.update([1, 0, 0], false), None, "in a song");
        assert_eq!(
            notice.update([1, 0, 0], true).as_deref(),
            Some("OPPONENT WAITING - BATTLE SINGLE")
        );
        assert_eq!(notice.update([2, 0, 0], true), None);
        assert_eq!(
            notice.update([2, 0, 1], true).as_deref(),
            Some("OPPONENT WAITING - BATTLE SINGLE / DUO")
        );
        assert_eq!(notice.update([0, 0, 0], true), None);
        assert!(notice.update([1, 0, 0], true).is_some());
    }
}
