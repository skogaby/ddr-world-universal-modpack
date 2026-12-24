//! The `online_battle` section — pure (`scripts/validate_online_battle.sh`).

use serde_json::{json, Value};

pub const ROOM_DIGITS: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transport {
    Online,
    Lan,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    pub transport: Transport,
    /// Four digits, or empty for the public queue.
    pub room: String,
    pub waiting_notices: bool,
    /// Only ever written by the operator.
    pub server_url: String,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            transport: Transport::Online,
            room: String::new(),
            waiting_notices: true,
            server_url: String::new(),
        }
    }
}

pub fn is_room(room: &str) -> bool {
    room.len() == ROOM_DIGITS && room.bytes().all(|b| b.is_ascii_digit())
}

impl Settings {
    /// Anything unreadable is the default.
    pub fn from_json(section: Option<&Value>) -> Self {
        let default = Settings::default();
        let Some(section) = section else {
            return default;
        };
        let text = |key: &str| section[key].as_str().unwrap_or_default().trim().to_owned();
        let room = match &section["room"] {
            // A code written as a number loses its leading zeros.
            Value::Number(n) => n.as_u64().map(|n| format!("{n:04}")).unwrap_or_default(),
            _ => text("room"),
        };
        Settings {
            transport: if text("transport").eq_ignore_ascii_case("lan") {
                Transport::Lan
            } else {
                Transport::Online
            },
            room: if is_room(&room) { room } else { String::new() },
            waiting_notices: section["waiting_notices"]
                .as_bool()
                .unwrap_or(default.waiting_notices),
            server_url: text("server_url"),
        }
    }

    pub fn to_json(&self) -> Value {
        json!({
            "transport": match self.transport {
                Transport::Online => "online",
                Transport::Lan => "lan",
            },
            "room": self.room,
            "waiting_notices": self.waiting_notices,
            "server_url": self.server_url,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_section_survives_its_round_trip() {
        let settings = Settings {
            transport: Transport::Lan,
            room: "0042".into(),
            waiting_notices: false,
            server_url: "https://example.net/service".into(),
        };
        assert_eq!(Settings::from_json(Some(&settings.to_json())), settings);
    }

    #[test]
    fn nonsense_is_the_default() {
        assert_eq!(Settings::from_json(None), Settings::default());
        for section in [
            json!({}),
            json!([]),
            json!({"transport": 5, "room": "12345", "waiting_notices": "x"}),
            json!({"room": "12a4"}),
            json!({"room": 12345}),
        ] {
            assert_eq!(Settings::from_json(Some(&section)), Settings::default());
        }
    }

    #[test]
    fn a_numeric_room_keeps_its_zeros() {
        let settings = Settings::from_json(Some(&json!({"room": 42})));
        assert_eq!(settings.room, "0042");
    }
}
