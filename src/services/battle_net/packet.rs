//! What the virtual network looks at inside the game's own packets — pure
//! (`scripts/validate_online_battle.sh`).
//!
//! A LibComm packet is `"MDX\0"`, type (u32 LE), size (u16 BE), CRC-16
//! (u16 BE), payload (`docs/in_shop_battle_system.md` §6). The relay carries
//! them unread; only the type matters here, and the song codes of the two
//! song-pick packets, because the game looks a partner's song up without a null
//! check.

pub const HEADER_LEN: usize = 12;

/// Stream packet types.
pub const SEARCH_FINISHED: u32 = 2;
const SONG_PICK_REPORT: u32 = 9;
const SONG_PICK_NOTICE: u32 = 10;
const SONG_PICK_LEN: usize = 16;

/// Datagram types: clocks of the start sync (0, 1), live scores (2, 3).
pub const DATAGRAM_TYPES: usize = 4;
pub const FIRST_SCORE_TYPE: usize = 2;

/// The type of the packet at the start of `bytes`.
pub fn kind(bytes: &[u8]) -> Option<u32> {
    if bytes.len() < HEADER_LEN || bytes[..4] != *b"MDX\0" {
        return None;
    }
    Some(u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]))
}

/// The packets of `bytes`, as far as they are whole: the game writes one packet
/// a call, and the relay keeps those boundaries.
pub fn packets(bytes: &[u8]) -> impl Iterator<Item = (u32, &[u8])> {
    let mut rest = bytes;
    std::iter::from_fn(move || {
        let kind = kind(rest)?;
        let size = usize::from(u16::from_be_bytes([rest[8], rest[9]]));
        if size < HEADER_LEN || size > rest.len() {
            return None;
        }
        let (packet, after) = rest.split_at(size);
        rest = after;
        Some((kind, &packet[HEADER_LEN..]))
    })
}

/// The songs picked in a packet; 0 (nothing picked yet) is left out.
pub fn picked_songs(kind: u32, payload: &[u8]) -> Vec<u32> {
    if !matches!(kind, SONG_PICK_REPORT | SONG_PICK_NOTICE) {
        return Vec::new();
    }
    payload
        .chunks_exact(SONG_PICK_LEN)
        .map(|pick| u32::from_le_bytes([pick[0], pick[1], pick[2], pick[3]]))
        .filter(|song| *song != 0)
        .collect()
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// A packet without a valid CRC, which nothing here checks.
    pub fn packet(kind: u32, payload: &[u8]) -> Vec<u8> {
        let mut out = b"MDX\0".to_vec();
        out.extend(kind.to_le_bytes());
        out.extend(((HEADER_LEN + payload.len()) as u16).to_be_bytes());
        out.extend([0, 0]);
        out.extend(payload);
        out
    }

    pub fn pick(songs: &[u32]) -> Vec<u8> {
        let mut payload = Vec::new();
        for song in songs {
            payload.extend(song.to_le_bytes());
            payload.extend([0; 12]);
        }
        packet(8 + songs.len() as u32, &payload)
    }

    #[test]
    fn packets_are_cut_apart() {
        let mut bytes = packet(2, &[0]);
        bytes.extend(packet(7, &[1; 8]));
        let whole = bytes.len();
        bytes.extend(&packet(3, &[0])[..5]);
        let read: Vec<_> = packets(&bytes).collect();
        assert_eq!(read, [(2, &[0][..]), (7, &[1; 8][..])]);
        assert!(whole < bytes.len());
        assert_eq!(packets(b"GET / HTTP/1.1\r\n").count(), 0);
        let mut endless = packet(2, &[0]);
        endless[8..10].fill(0);
        assert_eq!(packets(&endless).count(), 0);
    }

    #[test]
    fn songs_are_read_from_the_fixtures() {
        let fixtures: serde_json::Value = serde_json::from_str(include_str!(concat!(
            env!("REPO_ROOT"),
            "/src/services/battle_net/fixtures/battle-v1.json"
        )))
        .unwrap();
        let songs = |name: &str| {
            let hex = fixtures["packets"]
                .as_array()
                .unwrap()
                .iter()
                .find(|p| p["name"] == name)
                .unwrap()["hex"]
                .as_str()
                .unwrap();
            let bytes: Vec<u8> = (0..hex.len())
                .step_by(2)
                .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
                .collect();
            let all: Vec<u32> = packets(&bytes)
                .flat_map(|(kind, payload)| picked_songs(kind, payload))
                .collect();
            all
        };
        assert_eq!(songs("song_pick_report"), [38903]);
        assert_eq!(songs("song_pick_notice"), [38903, 1]);
        assert!(songs("result_report").is_empty());
    }

    #[test]
    fn an_empty_pick_is_no_song() {
        let bytes = pick(&[5, 0]);
        let (kind, payload) = packets(&bytes).next().unwrap();
        assert_eq!(picked_songs(kind, payload), [5]);
    }
}
