//! The cabinet's side of matchmaking — pure (`scripts/validate_online_battle.sh`).
//!
//! [`Client`] joins what the link thread hears, what the game does, and the
//! virtual sockets. It decides what the game sees of its opponent
//! ([`Client::partner`]) and what is said to the server ([`Client::outgoing`]).
//!
//! The game side drives it like this: the matching screen opens
//! ([`Client::search`]), the game waits for [`Client::role`], the partner turns
//! [`Partner::Ready`] once the server has paired us, and LibComm finds it. From
//! then on only packets pass, until the game leaves the battle scenes
//! ([`Client::end`]). [`Client::cancel`] makes the partner disappear, which the
//! matching screen takes for "nobody there" and goes on as a normal game.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use super::protocol::{
    ClientMessage, Frame, PeerState, Role, ServerMessage, SongKey, Style, PROTOCOL_VERSION,
};
use super::vsocket::Sockets;

/// A lost link ends a search only after this long.
const SEARCH_WITHOUT_LINK: Duration = Duration::from_secs(5);
/// A search in which the server has not even given a role is hopeless.
const ROLE_LIMIT: Duration = Duration::from_secs(10);
/// An opponent, or a link of ours, may be away for this long during a match.
const AWAY_LIMIT: Duration = Duration::from_secs(45);

/// What identifies this cabinet to the server.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Identity {
    pub pcbid: String,
    pub soft_id: String,
    pub modpack_version: String,
}

/// What the game is shown of another cabinet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Partner {
    /// Nobody: battle can't be chosen, and a search ends.
    Absent,
    /// Somebody, but not one to connect to yet.
    Visible,
    /// The opponent: connect.
    Ready,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Link {
    Down {
        since: Option<Instant>,
    },
    /// Hello was sent.
    Greeting,
    Up {
        battle_enabled: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Battle {
    None,
    Searching {
        style: Style,
        role: Option<Role>,
        since: Instant,
    },
    Matched {
        style: Style,
        role: Role,
        since: Instant,
        match_id: String,
        resume_key: String,
        /// The opponent left for good.
        over: bool,
    },
    /// The search is over, and the game hasn't noticed yet.
    Cancelled,
}

/// Something the player or the log should hear of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Notice {
    LinkUp {
        battle_enabled: bool,
    },
    LinkLost,
    Role(Role),
    Paired {
        songs: usize,
    },
    Peer(PeerState),
    Refused {
        code: String,
        message: String,
        fatal: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outgoing {
    Text(String),
    Binary(Vec<u8>),
}

pub struct Client {
    identity: Identity,
    room: String,
    dev_autoplay: bool,
    songs: Vec<SongKey>,
    link: Link,
    battle: Battle,
    pub sockets: Sockets,
    /// Since when a link has been lost, during a match.
    away: Option<Instant>,
    waiting: [u32; 3],
    texts: VecDeque<String>,
    notices: Vec<Notice>,
}

impl Client {
    pub fn new(identity: Identity, room: String, dev_autoplay: bool) -> Self {
        Client {
            identity,
            room,
            dev_autoplay,
            songs: Vec::new(),
            link: Link::Down { since: None },
            battle: Battle::None,
            sockets: Sockets::default(),
            away: None,
            waiting: [0; 3],
            texts: VecDeque::new(),
            notices: Vec::new(),
        }
    }

    // ── What the game sees ──────────────────────────────────────────

    pub fn partner(&self, now: Instant) -> Partner {
        // A short interruption doesn't end a search.
        let bridged = match self.link {
            Link::Down { since: Some(since) } => {
                now.saturating_duration_since(since) < SEARCH_WITHOUT_LINK
            }
            Link::Down { since: None } => false,
            Link::Greeting => true,
            Link::Up { battle_enabled } => battle_enabled,
        };
        match &self.battle {
            Battle::None if self.is_up() && !self.needs_room() => Partner::Visible,
            Battle::Searching { role, since, .. } if bridged => {
                let hopeless = role.is_none() && now.saturating_duration_since(*since) > ROLE_LIMIT;
                if hopeless {
                    Partner::Absent
                } else {
                    Partner::Visible
                }
            }
            Battle::Matched { over: false, .. } => Partner::Ready,
            _ => Partner::Absent,
        }
    }

    /// The role of the current search or match, once the server has given it.
    pub fn role(&self) -> Option<Role> {
        match &self.battle {
            Battle::Searching { role, .. } => *role,
            Battle::Matched { role, .. } => Some(*role),
            Battle::None | Battle::Cancelled => None,
        }
    }

    /// Whether the game must wait before it chooses its side.
    pub fn role_pending(&self) -> bool {
        matches!(self.battle, Battle::Searching { role: None, .. })
    }

    pub fn is_idle(&self) -> bool {
        matches!(self.battle, Battle::None)
    }

    /// Whether a search can still be cancelled.
    pub fn is_searching(&self) -> bool {
        matches!(self.battle, Battle::Searching { .. })
    }

    pub fn is_matched(&self) -> bool {
        matches!(self.battle, Battle::Matched { .. })
    }

    pub fn is_up(&self) -> bool {
        matches!(
            self.link,
            Link::Up {
                battle_enabled: true
            }
        )
    }

    /// With autoplay allowed in battle, only a room will do.
    fn needs_room(&self) -> bool {
        self.dev_autoplay && self.room.is_empty()
    }

    /// How many others wait in our room, by style.
    pub fn waiting(&self) -> [u32; 3] {
        self.waiting
    }

    // ── What the game does ──────────────────────────────────────────

    /// The matching screen opened.
    pub fn search(&mut self, style: Style, now: Instant) {
        self.end("a new search");
        if self.needs_room() {
            self.battle = Battle::Cancelled;
            return;
        }
        self.battle = Battle::Searching {
            style,
            role: None,
            since: now,
        };
        self.join();
    }

    /// The player gave up, or something can't work. The game notices by the
    /// partner's absence.
    pub fn cancel(&mut self) {
        if !matches!(self.battle, Battle::None) {
            self.end("cancelled");
            self.battle = Battle::Cancelled;
        }
    }

    /// The game left the battle.
    pub fn end(&mut self, reason: &str) {
        match std::mem::replace(&mut self.battle, Battle::None) {
            Battle::Searching { .. } => self.say(&ClientMessage::Leave),
            Battle::Matched { over, .. } => {
                if !over {
                    self.say(&ClientMessage::Finish {
                        reason: reason.to_owned(),
                    });
                }
                self.sockets.end();
            }
            Battle::None | Battle::Cancelled => {}
        }
    }

    /// The songs this cabinet has. Sent now, and with every new link.
    pub fn set_songs(&mut self, songs: Vec<SongKey>) {
        if songs != self.songs {
            self.songs = songs;
            self.say_songs();
        }
    }

    /// Whether this cabinet has songs that the opponent has not.
    pub fn lacks_songs(&self) -> bool {
        self.is_matched()
            && self
                .sockets
                .common_songs()
                .is_some_and(|n| n < self.songs.len())
    }

    pub fn has_songs(&self) -> bool {
        !self.songs.is_empty()
    }

    pub fn set_room(&mut self, room: String) {
        if room != self.room {
            self.room = room;
            self.waiting = [0; 3];
            self.say(&ClientMessage::Room {
                room: self.room.clone(),
            });
        }
    }

    // ── What the link does ──────────────────────────────────────────

    pub fn connected(&mut self) {
        self.texts.clear();
        self.link = Link::Greeting;
        let hello = ClientMessage::Hello {
            protocol: PROTOCOL_VERSION,
            pcbid: self.identity.pcbid.clone(),
            soft_id: self.identity.soft_id.clone(),
            modpack_version: self.identity.modpack_version.clone(),
            room: self.room.clone(),
            dev_autoplay: self.dev_autoplay,
        };
        self.text(&hello);
    }

    pub fn disconnected(&mut self, now: Instant) {
        if matches!(self.link, Link::Down { .. }) {
            return;
        }
        if matches!(self.link, Link::Up { .. }) {
            self.notices.push(Notice::LinkLost);
        }
        self.link = Link::Down { since: Some(now) };
        self.waiting = [0; 3];
        self.texts.clear();
        self.away(now);
    }

    /// Whether the link matters right now: then it is made again at once.
    pub fn is_urgent(&self) -> bool {
        matches!(
            self.battle,
            Battle::Searching { .. } | Battle::Matched { over: false, .. }
        )
    }

    pub fn received(&mut self, message: ServerMessage, now: Instant) {
        match message {
            ServerMessage::Welcome { battle_enabled } => {
                self.link = Link::Up { battle_enabled };
                self.notices.push(Notice::LinkUp { battle_enabled });
                self.say_songs();
                match &self.battle {
                    Battle::Searching { .. } => self.join(),
                    Battle::Matched {
                        match_id,
                        resume_key,
                        over: false,
                        ..
                    } => {
                        let resume = ClientMessage::Resume {
                            match_id: match_id.clone(),
                            resume_key: resume_key.clone(),
                        };
                        self.say(&resume);
                    }
                    _ => {}
                }
            }
            ServerMessage::Role { role: given } => {
                if let Battle::Searching { role, .. } = &mut self.battle {
                    // The game may have committed to an earlier answer.
                    if role.is_none() {
                        *role = Some(given);
                        self.notices.push(Notice::Role(given));
                    }
                }
            }
            ServerMessage::Paired {
                match_id,
                resume_key,
                songs,
            } => {
                let Battle::Searching {
                    style,
                    role: Some(role),
                    since,
                } = self.battle
                else {
                    // Cancelled in the meantime: "leave" is on its way.
                    return;
                };
                self.battle = Battle::Matched {
                    style,
                    role,
                    since,
                    match_id,
                    resume_key,
                    over: false,
                };
                self.notices.push(Notice::Paired { songs: songs.len() });
                let mut codes: Vec<u32> = songs.into_iter().map(|s| s.0).collect();
                codes.sort_unstable();
                self.sockets.begin(codes);
            }
            ServerMessage::Peer { state } => {
                if self.is_matched() {
                    self.notices.push(Notice::Peer(state));
                    self.peer(state, now);
                }
            }
            ServerMessage::Presence { waiting } => {
                self.waiting = waiting;
            }
            ServerMessage::Error {
                code,
                message,
                fatal,
            } => {
                match code.as_str() {
                    // The match is gone; the game finds out by itself.
                    "no_match" => self.peer(PeerState::Left, now),
                    "room_required" if self.is_searching() => self.battle = Battle::Cancelled,
                    _ => {}
                }
                self.notices.push(Notice::Refused {
                    code,
                    message,
                    fatal,
                });
            }
            ServerMessage::Unknown => {}
        }
    }

    /// A link is lost, ours or the opponent's.
    fn away(&mut self, now: Instant) {
        if self.is_matched() {
            self.away.get_or_insert(now);
            self.sockets.lost();
        }
    }

    /// To be called often: give up an opponent that stays away. The game itself
    /// has no limit for some of its waits.
    pub fn tick(&mut self, now: Instant) {
        let long = |since| now.saturating_duration_since(since) > AWAY_LIMIT;
        if self.away.is_some_and(long) {
            self.notices.push(Notice::Peer(PeerState::Left));
            self.say(&ClientMessage::Finish {
                reason: "the opponent stayed away".to_owned(),
            });
            self.peer(PeerState::Left, now);
        }
    }

    fn peer(&mut self, state: PeerState, now: Instant) {
        match state {
            PeerState::Lost => self.away(now),
            PeerState::Back => {
                self.away = None;
                self.sockets.back();
            }
            PeerState::Left => {
                let found_each_other = self.sockets.handshake_done();
                self.away = None;
                self.sockets.end();
                let Battle::Matched {
                    style,
                    role,
                    since,
                    over,
                    ..
                } = &mut self.battle
                else {
                    return;
                };
                if found_each_other {
                    *over = true;
                } else {
                    // It cancelled as we were paired. The game has chosen its
                    // side, and goes on searching with it.
                    self.battle = Battle::Searching {
                        style: *style,
                        role: Some(*role),
                        since: *since,
                    };
                    self.join();
                }
            }
        }
    }

    pub fn received_frame(&mut self, frame: Frame<'_>) {
        if self.is_matched() {
            self.sockets.frame(frame);
        }
    }

    /// The next message to write.
    pub fn outgoing(&mut self, now: Instant) -> Option<Outgoing> {
        if let Some(text) = self.texts.pop_front() {
            return Some(Outgoing::Text(text));
        }
        if !matches!(self.link, Link::Up { .. }) || !self.is_matched() {
            return None;
        }
        self.sockets.next_frame(now).map(Outgoing::Binary)
    }

    /// What happened since the last call.
    pub fn take_notices(&mut self) -> Vec<Notice> {
        std::mem::take(&mut self.notices)
    }

    fn join(&mut self) {
        if let Battle::Searching { style, role, .. } = self.battle {
            self.say(&ClientMessage::Join {
                style: style.code(),
                role,
            });
        }
    }

    fn say_songs(&mut self) {
        if self.has_songs() {
            self.say(&ClientMessage::Songs {
                songs: self.songs.clone(),
            });
        }
    }

    /// Say something on a link that is up. What can't be said is said again when
    /// the link is made, or no longer matters.
    fn say(&mut self, message: &ClientMessage) {
        if matches!(self.link, Link::Up { .. }) {
            self.text(message);
        }
    }

    fn text(&mut self, message: &ClientMessage) {
        if let Ok(text) = serde_json::to_string(message) {
            self.texts.push_back(text);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::packet::tests::packet;
    use super::*;

    const ID: &str = "00112233445566778899aabbccddeeff";

    struct Cabinet {
        client: Client,
        now: Instant,
    }

    impl Cabinet {
        fn new(room: &str, dev_autoplay: bool) -> Self {
            let identity = Identity {
                pcbid: "PCB".into(),
                soft_id: "MDX:J:F:M:2026091500".into(),
                modpack_version: "test".into(),
            };
            let mut client = Client::new(identity, room.into(), dev_autoplay);
            client.set_songs(vec![SongKey(1, 0), SongKey(2, 0)]);
            Cabinet {
                client,
                now: Instant::now(),
            }
        }

        fn up() -> Self {
            let mut c = Self::new("", false);
            c.connect();
            c
        }

        fn connect(&mut self) {
            self.client.connected();
            self.hear(ServerMessage::Welcome {
                battle_enabled: true,
            });
        }

        fn hear(&mut self, message: ServerMessage) {
            self.client.received(message, self.now);
        }

        /// The types of what is said.
        fn said(&mut self) -> Vec<String> {
            let mut said = Vec::new();
            while let Some(out) = self.client.outgoing(self.now) {
                said.push(match out {
                    Outgoing::Binary(_) => "frame".into(),
                    Outgoing::Text(text) => {
                        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
                        let kind = v["type"].as_str().unwrap().to_owned();
                        match v["role"].as_str() {
                            Some(role) => format!("{kind} {role}"),
                            None => kind,
                        }
                    }
                });
            }
            said
        }

        fn partner(&self) -> Partner {
            self.client.partner(self.now)
        }

        fn give_role(&mut self, role: Role) {
            self.hear(ServerMessage::Role { role });
        }

        fn pair(&mut self) {
            self.hear(ServerMessage::Paired {
                match_id: ID.into(),
                resume_key: "key".into(),
                songs: vec![SongKey(2, 0), SongKey(1, 0)],
            });
        }

        fn peer(&mut self, state: PeerState) {
            self.hear(ServerMessage::Peer { state });
        }

        /// Paired as the guest, with the two games connected.
        fn playing() -> Self {
            let mut c = Self::up();
            c.client.search(Style::Single, c.now);
            c.give_role(Role::Guest);
            c.pair();
            let fd = c.client.sockets.open(false);
            c.client.sockets.connect(fd, [10, 0, 0, 1]).unwrap();
            let finished = packet(2, &[0]);
            c.client.received_frame(Frame::StreamData {
                stream: 1,
                data: &finished,
            });
            c.said();
            c
        }
    }

    #[test]
    fn a_link_says_hello_then_its_songs() {
        let mut c = Cabinet::new("", false);
        assert_eq!(c.partner(), Partner::Absent);
        assert!(c.said().is_empty());
        c.client.connected();
        assert_eq!(c.said(), ["hello"]);
        assert_eq!(c.partner(), Partner::Absent);
        c.hear(ServerMessage::Welcome {
            battle_enabled: true,
        });
        assert_eq!(c.said(), ["songs"]);
        assert_eq!(c.partner(), Partner::Visible);
        // The same songs again say nothing.
        c.client.set_songs(vec![SongKey(1, 0), SongKey(2, 0)]);
        assert!(c.said().is_empty());
        c.client.set_songs(vec![SongKey(1, 0)]);
        assert_eq!(c.said(), ["songs"]);
    }

    #[test]
    fn a_server_without_battle_shows_nobody() {
        let mut c = Cabinet::new("", false);
        c.client.connected();
        c.hear(ServerMessage::Welcome {
            battle_enabled: false,
        });
        assert_eq!(c.partner(), Partner::Absent);
    }

    #[test]
    fn a_search_waits_for_its_role_and_its_opponent() {
        let mut c = Cabinet::up();
        c.said();
        c.client.search(Style::Duo, c.now);
        assert_eq!(c.said(), ["join"]);
        assert!(c.client.role_pending());
        assert_eq!(c.partner(), Partner::Visible);
        c.give_role(Role::Host);
        assert_eq!(c.client.role(), Some(Role::Host));
        // A later answer changes nothing: the game has chosen its side.
        c.give_role(Role::Guest);
        assert_eq!(c.client.role(), Some(Role::Host));
        c.pair();
        assert_eq!(c.partner(), Partner::Ready);
        assert_eq!(c.client.role(), Some(Role::Host));
        c.client.end("total result");
        assert_eq!(c.said(), ["finish"]);
        assert_eq!(c.partner(), Partner::Visible);
    }

    #[test]
    fn cancelling_makes_the_partner_disappear() {
        let mut c = Cabinet::up();
        c.said();
        c.client.search(Style::Single, c.now);
        c.client.cancel();
        assert_eq!(c.said(), ["join", "leave"]);
        assert_eq!(c.partner(), Partner::Absent);
        assert!(!c.client.role_pending());
        // The pairing that crossed it is ignored.
        c.give_role(Role::Host);
        c.pair();
        assert_eq!(c.partner(), Partner::Absent);
        // Until the game has left the screen.
        c.client.end("back to normal");
        assert_eq!(c.partner(), Partner::Visible);
        assert!(c.said().is_empty());
    }

    #[test]
    fn a_search_without_an_answer_is_given_up() {
        let mut c = Cabinet::up();
        c.client.search(Style::Single, c.now);
        c.now += ROLE_LIMIT;
        assert_eq!(c.partner(), Partner::Visible);
        c.now += Duration::from_secs(1);
        assert_eq!(c.partner(), Partner::Absent);
        // With a role it may last.
        c.give_role(Role::Host);
        assert_eq!(c.partner(), Partner::Visible);
    }

    #[test]
    fn a_search_survives_a_short_interruption() {
        let mut c = Cabinet::up();
        c.client.search(Style::Single, c.now);
        c.give_role(Role::Host);
        c.said();
        c.client.disconnected(c.now);
        c.now += Duration::from_secs(4);
        assert_eq!(c.partner(), Partner::Visible);
        assert!(c.client.is_urgent());
        c.connect();
        assert_eq!(c.said(), ["hello", "songs", "join host"]);
        assert_eq!(c.partner(), Partner::Visible);
        c.client.disconnected(c.now);
        c.now += Duration::from_secs(6);
        assert_eq!(c.partner(), Partner::Absent);
    }

    #[test]
    fn an_opponent_that_cancels_at_once_is_searched_again() {
        let mut c = Cabinet::up();
        c.client.search(Style::Single, c.now);
        c.give_role(Role::Guest);
        c.pair();
        c.said();
        c.peer(PeerState::Left);
        assert_eq!(c.partner(), Partner::Visible);
        assert_eq!(c.said(), ["join guest"]);
        c.pair();
        assert_eq!(c.partner(), Partner::Ready);
    }

    #[test]
    fn an_opponent_that_leaves_later_is_gone() {
        let mut c = Cabinet::playing();
        c.peer(PeerState::Left);
        assert_eq!(c.partner(), Partner::Absent);
        assert!(!c.client.is_urgent());
        c.client.end("fallback");
        assert!(c.said().is_empty(), "the server knows");
    }

    #[test]
    fn a_match_is_resumed_on_a_new_link() {
        let mut c = Cabinet::playing();
        let udp = c.client.sockets.open(true);
        c.client.disconnected(c.now);
        assert!(c.client.is_urgent());
        assert_eq!(c.partner(), Partner::Ready);
        c.now += Duration::from_secs(40);
        c.connect();
        assert_eq!(c.said(), ["hello", "songs", "resume"]);
        c.client.sockets.send_to(udp, &packet(2, &[0; 16])).unwrap();
        assert!(c.said().is_empty(), "not before the opponent is there");
        c.peer(PeerState::Back);
        c.client.sockets.send_to(udp, &packet(2, &[0; 16])).unwrap();
        assert_eq!(c.said(), ["frame"]);
    }

    #[test]
    fn a_match_that_is_gone_ends() {
        let mut c = Cabinet::playing();
        c.client.disconnected(c.now);
        c.connect();
        c.said();
        c.hear(ServerMessage::Error {
            code: "no_match".into(),
            message: String::new(),
            fatal: false,
        });
        assert_eq!(c.partner(), Partner::Absent);
        assert!(!c.client.is_urgent());
    }

    #[test]
    fn autoplay_needs_a_room() {
        let mut c = Cabinet::new("", true);
        c.connect();
        assert_eq!(c.partner(), Partner::Absent);
        c.said();
        c.client.search(Style::Single, c.now);
        assert!(c.said().is_empty());
        assert_eq!(c.partner(), Partner::Absent);
        c.client.end("back to normal");
        c.client.set_room("0042".into());
        assert_eq!(c.said(), ["room"]);
        assert_eq!(c.partner(), Partner::Visible);
        c.client.search(Style::Single, c.now);
        assert_eq!(c.said(), ["join"]);
    }

    #[test]
    fn nobody_waits_once_the_link_is_lost() {
        let mut c = Cabinet::up();
        c.hear(ServerMessage::Presence { waiting: [1, 0, 2] });
        assert_eq!(c.client.waiting(), [1, 0, 2]);
        c.client.disconnected(c.now);
        assert_eq!(c.client.waiting(), [0, 0, 0]);
    }

    #[test]
    fn a_new_search_ends_the_old_match() {
        let mut c = Cabinet::playing();
        c.client.search(Style::Double, c.now);
        assert_eq!(c.said(), ["finish", "join"]);
    }
}
