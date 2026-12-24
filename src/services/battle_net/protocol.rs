//! The battle link's messages — pure (no `crate::` imports;
//! `scripts/validate_online_battle.sh`).
//!
//! bemani-buddy's `battle-protocol` crate defines them; this is the cabinet's
//! side, tested against a copy of the same fixture file
//! (`src/services/battle_net/fixtures/battle-v1.json`). Text messages are JSON
//! ([`ClientMessage`] out, [`ServerMessage`] in), binary messages are relay
//! frames ([`Frame`]). Unknown JSON fields are ignored; an unknown message type
//! reads as [`ServerMessage::Unknown`], so a newer server may add some.

use serde::{Deserialize, Serialize};

pub const PROTOCOL_VERSION: u32 = 1;
/// Path of the link, below the e-amusement service's own.
pub const ROUTE: &str = "battle/v1";

/// The two cabinets' roles. The host is the game's LEFT cabinet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Host,
    Guest,
}

impl Role {
    /// The beacon's side byte: 0 LEFT, 1 RIGHT.
    pub fn side(self) -> u8 {
        match self {
            Role::Host => 0,
            Role::Guest => 1,
        }
    }
}

/// A battle style: the beacon's style code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Style {
    Single = 0,
    Double = 1,
    Duo = 2,
}

impl Style {
    pub fn code(self) -> u8 {
        self as u8
    }

    /// `None` for the game's "none" (0xFF) and anything unknown.
    pub fn from_code(code: u8) -> Option<Self> {
        [Style::Single, Style::Double, Style::Duo]
            .into_iter()
            .find(|style| style.code() == code)
    }

    pub fn label(self) -> &'static str {
        match self {
            Style::Single => "SINGLE",
            Style::Double => "DOUBLE",
            Style::Duo => "DUO",
        }
    }
}

/// A song: its code, and FNV-1a (32 bits) of its basename.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct SongKey(pub u32, pub u32);

impl SongKey {
    pub fn new(code: u32, basename: &[u8]) -> Self {
        let hash = basename.iter().fold(0x811c_9dc5_u32, |hash, byte| {
            (hash ^ u32::from(*byte)).wrapping_mul(0x0100_0193)
        });
        SongKey(code, hash)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClientMessage {
    Hello {
        protocol: u32,
        pcbid: String,
        soft_id: String,
        modpack_version: String,
        room: String,
        dev_autoplay: bool,
    },
    Songs {
        songs: Vec<SongKey>,
    },
    Room {
        room: String,
    },
    Join {
        style: u8,
        #[serde(skip_serializing_if = "Option::is_none")]
        role: Option<Role>,
    },
    Leave,
    Resume {
        match_id: String,
        resume_key: String,
    },
    Finish {
        reason: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PeerState {
    Lost,
    Back,
    Left,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerMessage {
    Welcome {
        battle_enabled: bool,
    },
    Role {
        role: Role,
    },
    Paired {
        match_id: String,
        resume_key: String,
        songs: Vec<SongKey>,
    },
    Peer {
        state: PeerState,
    },
    Presence {
        waiting: [u32; 3],
    },
    Error {
        code: String,
        message: String,
        fatal: bool,
    },
    #[serde(other)]
    Unknown,
}

/// Largest payload of a frame.
pub const MAX_PAYLOAD: usize = 1024;

/// A relay frame: `u8 kind`, `u8 0`, `u16 stream` (LE), payload.
///
/// Streams outlive a lost link. Both sides count the frames of streams (open, data,
/// close); when a link is back, each says how many it has received ([`Frame::Resync`])
/// and the other sends what follows once more. From the loss until that count arrives,
/// a side sends no stream frames and ignores those that arrive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Frame<'a> {
    StreamOpen { stream: u16, address: [u8; 4] },
    StreamData { stream: u16, data: &'a [u8] },
    StreamClose { stream: u16 },
    Datagram { data: &'a [u8] },
    Resync { received: u32 },
}

impl<'a> Frame<'a> {
    pub fn decode(message: &'a [u8]) -> Option<Self> {
        let [kind, 0, lo, hi, payload @ ..] = message else {
            return None;
        };
        if payload.len() > MAX_PAYLOAD {
            return None;
        }
        let stream = u16::from_le_bytes([*lo, *hi]);
        Some(match kind {
            1 => Frame::StreamOpen {
                stream,
                address: payload.try_into().ok()?,
            },
            2 if !payload.is_empty() => Frame::StreamData {
                stream,
                data: payload,
            },
            3 if payload.is_empty() => Frame::StreamClose { stream },
            4 if !payload.is_empty() && stream == 0 => Frame::Datagram { data: payload },
            5 if stream == 0 => Frame::Resync {
                received: u32::from_le_bytes(payload.try_into().ok()?),
            },
            _ => return None,
        })
    }

    pub fn encode(&self) -> Vec<u8> {
        let count;
        let (kind, stream, payload): (u8, u16, &[u8]) = match self {
            Frame::StreamOpen { stream, address } => (1, *stream, address),
            Frame::StreamData { stream, data } => (2, *stream, data),
            Frame::StreamClose { stream } => (3, *stream, &[]),
            Frame::Datagram { data } => (4, 0, data),
            Frame::Resync { received } => {
                count = received.to_le_bytes();
                (5, 0, &count)
            }
        };
        let mut out = Vec::with_capacity(4 + payload.len());
        out.extend([kind, 0]);
        out.extend(stream.to_le_bytes());
        out.extend(payload);
        out
    }
}

/// The link's URL for an e-amusement service URL: its scheme becomes `ws`
/// (`wss` for `https`), and [`ROUTE`] is appended to its path.
pub fn link_url(services: &str) -> Option<String> {
    let (scheme, rest) = services.trim().split_once("://")?;
    let scheme = match scheme.to_ascii_lowercase().as_str() {
        "http" | "ws" => "ws",
        "https" | "wss" => "wss",
        _ => return None,
    };
    let rest = rest.split(['?', '#']).next()?.trim_end_matches('/');
    if rest.is_empty() || rest.starts_with('/') {
        return None;
    }
    Some(format!("{scheme}://{rest}/{ROUTE}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn fixtures() -> Value {
        serde_json::from_str(include_str!(concat!(
            env!("REPO_ROOT"),
            "/src/services/battle_net/fixtures/battle-v1.json"
        )))
        .unwrap()
    }

    fn unhex(s: &str) -> Vec<u8> {
        (0..s.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
            .collect()
    }

    #[test]
    fn client_messages_are_the_fixtures() {
        let ours = [
            ClientMessage::Hello {
                protocol: PROTOCOL_VERSION,
                pcbid: "01201000000000000001".into(),
                soft_id: "MDX:J:F:M:2026091500".into(),
                modpack_version: "1.2.3".into(),
                room: String::new(),
                dev_autoplay: false,
            },
            ClientMessage::Songs {
                songs: vec![SongKey(38903, 0xdead_beef), SongKey(1, 0)],
            },
            ClientMessage::Room {
                room: "4821".into(),
            },
            ClientMessage::Join {
                style: Style::Single.code(),
                role: None,
            },
            ClientMessage::Join {
                style: Style::Duo.code(),
                role: Some(Role::Guest),
            },
            ClientMessage::Leave,
            ClientMessage::Resume {
                match_id: "00112233445566778899aabbccddeeff".into(),
                resume_key: "ffeeddccbbaa99887766554433221100".into(),
            },
            ClientMessage::Finish {
                reason: "total result".into(),
            },
        ];
        assert_eq!(serde_json::to_value(ours).unwrap(), fixtures()["client"]);
    }

    #[test]
    fn server_messages_are_read() {
        let read: Vec<ServerMessage> =
            serde_json::from_value(fixtures()["server"].clone()).unwrap();
        assert_eq!(
            read,
            [
                ServerMessage::Welcome {
                    battle_enabled: true
                },
                ServerMessage::Role { role: Role::Host },
                ServerMessage::Paired {
                    match_id: "00112233445566778899aabbccddeeff".into(),
                    resume_key: "ffeeddccbbaa99887766554433221100".into(),
                    songs: vec![SongKey(38903, 0xdead_beef)],
                },
                ServerMessage::Peer {
                    state: PeerState::Lost
                },
                ServerMessage::Peer {
                    state: PeerState::Back
                },
                ServerMessage::Peer {
                    state: PeerState::Left
                },
                ServerMessage::Presence { waiting: [1, 0, 2] },
                ServerMessage::Error {
                    code: "protocol_version".into(),
                    message: "this server speaks version 1".into(),
                    fatal: true,
                },
            ]
        );
        let newer = r#"{"type":"fireworks","colour":"red"}"#;
        assert_eq!(
            serde_json::from_str::<ServerMessage>(newer).unwrap(),
            ServerMessage::Unknown
        );
    }

    #[test]
    fn frames_are_the_fixtures() {
        let ours = [
            Frame::StreamOpen {
                stream: 1,
                address: [10, 20, 30, 40],
            },
            Frame::StreamData {
                stream: 0x0102,
                data: b"abc",
            },
            Frame::StreamClose { stream: 1 },
            Frame::Datagram { data: b"\x00\xff" },
            Frame::Resync { received: 258 },
        ];
        let theirs = fixtures()["frames"].clone();
        for (frame, fixture) in ours.iter().zip(theirs.as_array().unwrap()) {
            let bytes = unhex(fixture["hex"].as_str().unwrap());
            assert_eq!(frame.encode(), bytes);
            assert_eq!(Frame::decode(&bytes), Some(*frame));
        }
    }

    #[test]
    fn malformed_frames_are_refused() {
        for bad in [
            &[][..],
            &[1, 0, 1],
            &[9, 0, 0, 0],
            &[3, 1, 0, 0],
            &[1, 0, 1, 0, 1, 2, 3],
            &[2, 0, 1, 0],
            &[3, 0, 1, 0, 0],
            &[4, 0, 1, 0, 0],
        ] {
            assert_eq!(Frame::decode(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn song_hashes_are_fnv1a() {
        assert_eq!(SongKey::new(7, b"foobar"), SongKey(7, 0xbf9c_f968));
    }

    #[test]
    fn urls_come_from_the_services_url() {
        for (services, link) in [
            ("http://127.0.0.1:5720", "ws://127.0.0.1:5720/battle/v1"),
            ("http://host:80/", "ws://host:80/battle/v1"),
            ("HTTPS://host/core/", "wss://host/core/battle/v1"),
            ("http://host/x?y=1", "ws://host/x/battle/v1"),
        ] {
            assert_eq!(link_url(services).as_deref(), Some(link));
        }
        for bad in ["", "host:80", "ftp://host", "http://", "http:///x"] {
            assert_eq!(link_url(bad), None, "{bad:?}");
        }
    }
}
