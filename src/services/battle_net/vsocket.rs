//! The virtual sockets the game's battle code gets in ONLINE mode — pure
//! (`scripts/validate_online_battle.sh`).
//!
//! LibComm opens a listening TCP socket on both cabinets, a UDP socket, and (on
//! the guest) a TCP connection. None of them exists: a *stream* is a number that
//! both cabinets know, its bytes travel as relay frames, and so do datagrams. No
//! port is opened, so two games on one computer don't get in each other's way.
//!
//! What the game sees is a LAN with these properties:
//! - a connection is made at once while the opponent is there, and waits in the
//!   listener's queue until the opponent's game accepts it. (The game gives a
//!   connection 300 *frames*, less than a second at 360 fps.)
//! - a lost link is silence: connections stand, and what was on the way is sent
//!   again when the link is back (see [`Frame`]). The game doesn't use its
//!   connection during a song, so it doesn't notice at all then. When the opponent
//!   is gone for good, every connection breaks.
//! - datagrams may be replaced by newer ones of their type, and live scores are
//!   sent at most 30 times a second.

use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant};

use super::packet;
use super::protocol::Frame;

/// Virtual descriptors start here: positive, as the game requires, and far from
/// any real one.
pub const FIRST_FD: i32 = 0x6000_0000;
const LAST_FD: i32 = 0x6fff_ffff;

/// Datagrams waiting to be read. The game reads 128 a frame.
const MAX_DATAGRAMS: usize = 256;
/// Bytes waiting to be read on a stream: far more than a battle ever queues.
const MAX_STREAM_BYTES: usize = 256 * 1024;
/// Stream frames waiting to be sent.
const MAX_OUTBOUND: usize = 1024;

const SCORE_INTERVAL: Duration = Duration::from_millis(33);
const CLOCK_INTERVAL: Duration = Duration::from_millis(8);

pub fn is_virtual(fd: i32) -> bool {
    (FIRST_FD..=LAST_FD).contains(&fd)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NetError {
    /// Nothing now; try again.
    WouldBlock,
    /// Not possible (any more).
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Socket {
    Tcp,
    Listener,
    Stream(u16),
    Udp { port: u16 },
}

#[derive(Debug, Default)]
struct Stream {
    address: [u8; 4],
    received: VecDeque<u8>,
    /// Closed by the opponent, or broken.
    closed: bool,
}

/// Why an outgoing or incoming song pick was stopped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownSong {
    pub song: u32,
    pub incoming: bool,
}

/// All virtual sockets, and the frames they want sent.
#[derive(Debug, Default)]
pub struct Sockets {
    sockets: HashMap<i32, Socket>,
    next_fd: i32,
    streams: HashMap<u16, Stream>,
    next_stream: u16,
    /// Streams the opponent opened that the game has not accepted.
    pending: VecDeque<u16>,
    datagrams: VecDeque<Vec<u8>>,

    /// Whether there is an opponent, if only one whose link is lost just now.
    live: bool,
    /// A link was lost, and the opponent hasn't said yet what it has.
    silent: bool,
    /// The songs both cabinets have; empty = not known, nothing is checked.
    songs: Vec<u32>,
    unknown_song: Option<UnknownSong>,
    /// A "search finished" packet passed: the two games know each other.
    handshake: bool,

    /// Every stream frame of the match (a few kilobytes), and how many of them are
    /// on the current link.
    sent_frames: Vec<Vec<u8>>,
    on_link: usize,
    /// How many of the opponent's have arrived.
    received_frames: u32,
    /// To be said before anything else.
    resync: bool,
    /// The newest datagram of each type, and when one was last sent.
    newest: [Option<Vec<u8>>; packet::DATAGRAM_TYPES],
    sent: [Option<Instant>; packet::DATAGRAM_TYPES],
}

impl Sockets {
    // ── The match ───────────────────────────────────────────────────

    /// A match begins: `songs` (sorted) are the songs in common.
    pub fn begin(&mut self, songs: Vec<u32>) {
        self.break_streams();
        self.sent_frames.clear();
        self.on_link = 0;
        self.received_frames = 0;
        self.silent = false;
        self.resync = false;
        self.live = true;
        self.songs = songs;
        self.unknown_song = None;
        self.handshake = false;
    }

    /// The match is over: every stream breaks.
    pub fn end(&mut self) {
        self.break_streams();
        self.live = false;
    }

    /// The opponent's link, or ours, is lost.
    pub fn lost(&mut self) {
        self.silent = true;
        self.resync = false;
        self.datagrams.clear();
        self.newest = Default::default();
    }

    /// Both links are there again.
    pub fn back(&mut self) {
        self.lost();
        self.resync = self.live;
    }

    /// Whether the two games have finished finding each other.
    pub fn handshake_done(&self) -> bool {
        self.handshake
    }

    /// How many songs both cabinets have. `None`: it isn't known.
    pub fn common_songs(&self) -> Option<usize> {
        (!self.songs.is_empty()).then_some(self.songs.len())
    }

    /// Whether both cabinets have a song.
    pub fn is_common_song(&self, code: u32) -> bool {
        self.songs.is_empty() || self.songs.binary_search(&code).is_ok()
    }

    /// A song pick that was stopped, once.
    pub fn take_unknown_song(&mut self) -> Option<UnknownSong> {
        self.unknown_song.take()
    }

    fn break_streams(&mut self) {
        for stream in self.streams.values_mut() {
            stream.closed = true;
            stream.received.clear();
        }
        self.pending.clear();
        self.datagrams.clear();
        self.newest = Default::default();
    }

    // ── From the link ───────────────────────────────────────────────

    pub fn frame(&mut self, frame: Frame<'_>) {
        if !self.live {
            return;
        }
        match frame {
            Frame::Resync { received } => {
                let received = usize::try_from(received).unwrap_or(usize::MAX);
                self.on_link = received.min(self.sent_frames.len());
                self.silent = false;
                return;
            }
            Frame::Datagram { .. } => {}
            _ if self.silent => return,
            _ => self.received_frames = self.received_frames.wrapping_add(1),
        }
        match frame {
            Frame::Resync { .. } => {}
            Frame::StreamOpen { stream, address } => {
                self.streams.insert(
                    stream,
                    Stream {
                        address,
                        ..Stream::default()
                    },
                );
                self.pending.push_back(stream);
            }
            Frame::StreamData { stream, data } => {
                if !self.checked(data, true) {
                    self.close_stream(stream, true);
                    return;
                }
                if let Some(s) = self.streams.get_mut(&stream).filter(|s| !s.closed) {
                    if s.received.len() + data.len() > MAX_STREAM_BYTES {
                        self.close_stream(stream, true);
                    } else {
                        s.received.extend(data);
                    }
                }
            }
            Frame::StreamClose { stream } => self.close_stream(stream, false),
            Frame::Datagram { data } => {
                if self.datagrams.len() == MAX_DATAGRAMS {
                    self.datagrams.pop_front();
                }
                self.datagrams.push_back(data.to_vec());
            }
        }
    }

    /// The next frame to send: streams first, then whatever datagram is due.
    pub fn next_frame(&mut self, now: Instant) -> Option<Vec<u8>> {
        if std::mem::take(&mut self.resync) {
            let received = self.received_frames;
            return Some(Frame::Resync { received }.encode());
        }
        if self.silent {
            return None;
        }
        if let Some(frame) = self.sent_frames.get(self.on_link) {
            self.on_link += 1;
            return Some(frame.clone());
        }
        for kind in 0..packet::DATAGRAM_TYPES {
            let interval = if kind >= packet::FIRST_SCORE_TYPE {
                SCORE_INTERVAL
            } else {
                CLOCK_INTERVAL
            };
            let due = self.sent[kind]
                .map_or(true, |last| now.saturating_duration_since(last) >= interval);
            if due {
                if let Some(data) = self.newest[kind].take() {
                    self.sent[kind] = Some(now);
                    return Some(Frame::Datagram { data: &data }.encode());
                }
            }
        }
        None
    }

    // ── From the game ───────────────────────────────────────────────

    pub fn open(&mut self, udp: bool) -> i32 {
        let socket = if udp {
            Socket::Udp { port: 0 }
        } else {
            Socket::Tcp
        };
        self.add(socket)
    }

    fn add(&mut self, socket: Socket) -> i32 {
        // More sockets than a session can open; a wrap skips what is in use.
        loop {
            let fd = FIRST_FD + self.next_fd;
            self.next_fd = (self.next_fd + 1) % (LAST_FD - FIRST_FD);
            if let std::collections::hash_map::Entry::Vacant(slot) = self.sockets.entry(fd) {
                slot.insert(socket);
                return fd;
            }
        }
    }

    pub fn bind(&mut self, fd: i32, port: u16) -> Result<(), NetError> {
        match self.sockets.get_mut(&fd) {
            Some(Socket::Udp { port: bound }) => *bound = port,
            Some(_) => {}
            None => return Err(NetError::Failed),
        }
        Ok(())
    }

    pub fn listen(&mut self, fd: i32) -> Result<(), NetError> {
        let socket = self.sockets.get_mut(&fd).ok_or(NetError::Failed)?;
        if !matches!(socket, Socket::Tcp | Socket::Listener) {
            return Err(NetError::Failed);
        }
        *socket = Socket::Listener;
        Ok(())
    }

    /// The next connection, and the address its cabinet believes it has.
    pub fn accept(&mut self, fd: i32) -> Result<(i32, [u8; 4]), NetError> {
        if self.sockets.get(&fd) != Some(&Socket::Listener) {
            return Err(NetError::Failed);
        }
        while let Some(stream) = self.pending.pop_front() {
            let Some(s) = self.streams.get(&stream) else {
                continue;
            };
            // One that was closed again is accepted only for what it brought.
            if s.closed && s.received.is_empty() {
                self.streams.remove(&stream);
                continue;
            }
            let address = s.address;
            return Ok((self.add(Socket::Stream(stream)), address));
        }
        Err(NetError::WouldBlock)
    }

    /// Connect to the opponent, from `own_address`.
    pub fn connect(&mut self, fd: i32, own_address: [u8; 4]) -> Result<(), NetError> {
        match self.sockets.get(&fd) {
            Some(Socket::Stream(stream)) if self.is_open(*stream) => return Ok(()),
            Some(Socket::Tcp) if self.live => {}
            _ => return Err(NetError::Failed),
        }
        self.next_stream = self.next_stream.wrapping_add(1).max(1);
        let stream = self.next_stream;
        self.streams.insert(
            stream,
            Stream {
                address: own_address,
                ..Stream::default()
            },
        );
        self.sockets.insert(fd, Socket::Stream(stream));
        self.push(
            Frame::StreamOpen {
                stream,
                address: own_address,
            }
            .encode(),
        );
        Ok(())
    }

    fn is_open(&self, stream: u16) -> bool {
        self.streams.get(&stream).is_some_and(|s| !s.closed)
    }

    /// Whether a connection stands; and who is at the other end.
    pub fn peer(&self, fd: i32) -> Result<[u8; 4], NetError> {
        match self.sockets.get(&fd) {
            Some(Socket::Stream(stream)) => self
                .streams
                .get(stream)
                .filter(|s| !s.closed)
                .map(|s| s.address)
                .ok_or(NetError::Failed),
            _ => Err(NetError::Failed),
        }
    }

    pub fn send(&mut self, fd: i32, data: &[u8]) -> Result<usize, NetError> {
        let stream = match self.sockets.get(&fd) {
            Some(Socket::Stream(stream)) if self.is_open(*stream) => *stream,
            _ => return Err(NetError::Failed),
        };
        if data.is_empty() {
            return Ok(0);
        }
        if !self.checked(data, false) || self.sent_frames.len() - self.on_link >= MAX_OUTBOUND {
            self.close_stream(stream, true);
            return Err(NetError::Failed);
        }
        for data in data.chunks(super::protocol::MAX_PAYLOAD) {
            self.push(Frame::StreamData { stream, data }.encode());
        }
        Ok(data.len())
    }

    /// Received bytes; `Ok(0)` once the connection is closed and all is read.
    pub fn recv(&mut self, fd: i32, buffer: &mut [u8]) -> Result<usize, NetError> {
        let Some(Socket::Stream(stream)) = self.sockets.get(&fd) else {
            return Err(NetError::Failed);
        };
        let stream = self.streams.get_mut(stream).ok_or(NetError::Failed)?;
        if stream.received.is_empty() {
            return if stream.closed {
                Ok(0)
            } else {
                Err(NetError::WouldBlock)
            };
        }
        let n = buffer.len().min(stream.received.len());
        for (to, from) in buffer.iter_mut().zip(stream.received.drain(..n)) {
            *to = from;
        }
        Ok(n)
    }

    pub fn send_to(&mut self, fd: i32, data: &[u8]) -> Result<usize, NetError> {
        if !matches!(self.sockets.get(&fd), Some(Socket::Udp { .. })) {
            return Err(NetError::Failed);
        }
        // To nobody: lost, as datagrams may be.
        if self.live && !self.silent {
            let kind = packet::kind(data).and_then(|k| usize::try_from(k).ok());
            if let Some(slot) = kind.and_then(|k| self.newest.get_mut(k)) {
                *slot = Some(data.to_vec());
            }
        }
        Ok(data.len())
    }

    /// The next datagram's length, and the port it must seem to come from: the
    /// game drops what doesn't come from its own port.
    pub fn recv_from(&mut self, fd: i32, buffer: &mut [u8]) -> Result<(usize, u16), NetError> {
        let Some(Socket::Udp { port }) = self.sockets.get(&fd) else {
            return Err(NetError::Failed);
        };
        let data = self.datagrams.pop_front().ok_or(NetError::WouldBlock)?;
        let n = buffer.len().min(data.len());
        buffer[..n].copy_from_slice(&data[..n]);
        Ok((n, *port))
    }

    pub fn close(&mut self, fd: i32) {
        if let Some(Socket::Stream(stream)) = self.sockets.remove(&fd) {
            self.close_stream(stream, true);
            self.streams.remove(&stream);
        }
    }

    /// Close a stream; `tell` the opponent if it doesn't know.
    fn close_stream(&mut self, stream: u16, tell: bool) {
        let Some(s) = self.streams.get_mut(&stream).filter(|s| !s.closed) else {
            return;
        };
        s.closed = true;
        if tell {
            self.push(Frame::StreamClose { stream }.encode());
        }
    }

    fn push(&mut self, frame: Vec<u8>) {
        if self.live {
            self.sent_frames.push(frame);
        }
    }

    /// Look at packets that pass; `false` if one names a song that not both
    /// cabinets have.
    fn checked(&mut self, data: &[u8], incoming: bool) -> bool {
        for (kind, payload) in packet::packets(data) {
            if kind == packet::SEARCH_FINISHED {
                self.handshake = true;
            }
            let unknown = packet::picked_songs(kind, payload)
                .into_iter()
                .find(|song| !self.is_common_song(*song));
            if let Some(song) = unknown {
                self.unknown_song = Some(UnknownSong { song, incoming });
                return false;
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::super::packet::tests::{packet, pick};
    use super::*;

    const GUEST: [u8; 4] = [10, 9, 8, 7];

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    /// Two games' sockets and the relay between them.
    struct Pair {
        host: Sockets,
        guest: Sockets,
        now: Instant,
    }

    impl Pair {
        fn new() -> Self {
            let mut pair = Pair {
                host: Sockets::default(),
                guest: Sockets::default(),
                now: Instant::now(),
            };
            pair.host.begin(vec![1, 5, 9]);
            pair.guest.begin(vec![1, 5, 9]);
            pair
        }

        fn relay(&mut self) -> usize {
            let mut n = 0;
            while let Some(f) = self.guest.next_frame(self.now) {
                self.host.frame(Frame::decode(&f).unwrap());
                n += 1;
            }
            while let Some(f) = self.host.next_frame(self.now) {
                self.guest.frame(Frame::decode(&f).unwrap());
                n += 1;
            }
            n
        }

        /// Connected: the host's and the guest's descriptor.
        fn connected(&mut self) -> (i32, i32) {
            let listener = self.listener();
            let guest = self.guest.open(false);
            self.guest.connect(guest, GUEST).unwrap();
            self.relay();
            let (host, address) = self.host.accept(listener).unwrap();
            assert_eq!(address, GUEST);
            (host, guest)
        }

        fn listener(&mut self) -> i32 {
            let fd = self.host.open(false);
            self.host.bind(fd, 5700).unwrap();
            self.host.listen(fd).unwrap();
            fd
        }
    }

    fn read(s: &mut Sockets, fd: i32) -> Result<Vec<u8>, NetError> {
        let mut buffer = [0; 1004];
        s.recv(fd, &mut buffer).map(|n| buffer[..n].to_vec())
    }

    #[test]
    fn bytes_go_both_ways_in_order() {
        let mut p = Pair::new();
        let (host, guest) = p.connected();
        assert!(is_virtual(host) && is_virtual(guest));
        assert_eq!(read(&mut p.host, host), Err(NetError::WouldBlock));
        p.guest.send(guest, &packet(0, &[1; 56])).unwrap();
        p.guest.send(guest, &packet(3, &[0])).unwrap();
        p.host.send(host, b"reply").unwrap();
        p.relay();
        let mut expected = packet(0, &[1; 56]);
        expected.extend(packet(3, &[0]));
        assert_eq!(read(&mut p.host, host).unwrap(), expected);
        assert_eq!(read(&mut p.guest, guest).unwrap(), b"reply");
        // A short buffer takes a part.
        p.host.send(host, b"abcdef").unwrap();
        p.relay();
        let mut four = [0; 4];
        assert_eq!(p.guest.recv(guest, &mut four), Ok(4));
        assert_eq!(p.guest.recv(guest, &mut four), Ok(2));
        assert_eq!(four[..2], *b"ef");
    }

    #[test]
    fn a_connection_waits_to_be_accepted_with_what_it_brought() {
        let mut p = Pair::new();
        let guest = p.guest.open(false);
        p.guest.connect(guest, GUEST).unwrap();
        p.guest.send(guest, b"early").unwrap();
        p.relay();
        let listener = p.listener();
        let (host, _) = p.host.accept(listener).unwrap();
        assert_eq!(read(&mut p.host, host).unwrap(), b"early");
        assert_eq!(p.host.accept(listener), Err(NetError::WouldBlock));
    }

    #[test]
    fn closing_is_seen_after_the_last_bytes() {
        let mut p = Pair::new();
        let (host, guest) = p.connected();
        p.guest.send(guest, b"last").unwrap();
        p.guest.close(guest);
        p.relay();
        assert_eq!(p.host.peer(host), Err(NetError::Failed));
        assert_eq!(read(&mut p.host, host).unwrap(), b"last");
        assert_eq!(read(&mut p.host, host).unwrap(), b"");
        assert_eq!(p.host.send(host, b"x"), Err(NetError::Failed));
        assert_eq!(read(&mut p.guest, guest), Err(NetError::Failed));
        // Closing the other end too says nothing more.
        p.host.close(host);
        assert_eq!(p.relay(), 0);
    }

    #[test]
    fn a_connection_closed_before_it_was_accepted_is_never_seen() {
        let mut p = Pair::new();
        let listener = p.listener();
        let guest = p.guest.open(false);
        p.guest.connect(guest, GUEST).unwrap();
        p.guest.close(guest);
        p.relay();
        assert_eq!(p.host.accept(listener), Err(NetError::WouldBlock));
    }

    #[test]
    fn a_lost_link_is_only_silence() {
        let mut p = Pair::new();
        let (host, guest) = p.connected();
        p.guest.send(guest, b"one ").unwrap();
        p.relay();
        p.guest.send(guest, b"two ").unwrap();
        while p.guest.next_frame(p.now).is_some() {} // on a link that breaks
        p.guest.lost();
        p.host.lost();
        p.guest.send(guest, b"three ").unwrap();
        assert_eq!(p.relay(), 0);
        assert!(p.guest.peer(guest).is_ok() && p.host.peer(host).is_ok());
        assert_eq!(read(&mut p.host, host).unwrap(), b"one ");
        assert_eq!(read(&mut p.host, host), Err(NetError::WouldBlock));
        p.host.back();
        p.guest.back();
        p.guest.send(guest, b"four").unwrap();
        p.relay();
        p.relay();
        assert_eq!(read(&mut p.host, host).unwrap(), b"two three four");
        p.host.send(host, b"yes").unwrap();
        p.relay();
        assert_eq!(read(&mut p.guest, guest).unwrap(), b"yes");
    }

    #[test]
    fn frames_that_cross_a_loss_are_not_taken_twice() {
        let mut p = Pair::new();
        let (host, guest) = p.connected();
        p.guest.send(guest, b"one ").unwrap();
        assert!(p.guest.next_frame(p.now).is_some()); // lost with the host's link
        p.host.lost();
        p.guest.send(guest, b"two").unwrap();
        // Sent before the guest hears of it, and relayed to the new link.
        let crossing = p.guest.next_frame(p.now).unwrap();
        p.host.back();
        p.host.frame(Frame::decode(&crossing).unwrap());
        p.guest.lost();
        p.guest.back();
        p.relay();
        p.relay();
        assert_eq!(read(&mut p.host, host).unwrap(), b"one two");
    }

    #[test]
    fn the_end_of_a_match_breaks_streams() {
        let mut p = Pair::new();
        let (host, _) = p.connected();
        p.host.end();
        assert_eq!(read(&mut p.host, host).unwrap(), b"");
        assert_eq!(p.host.peer(host), Err(NetError::Failed));
        let again = p.host.open(false);
        assert_eq!(p.host.connect(again, GUEST), Err(NetError::Failed));
    }

    #[test]
    fn datagrams_are_replaced_by_newer_ones() {
        let mut p = Pair::new();
        let guest = p.guest.open(true);
        p.guest.bind(guest, 5700).unwrap();
        let host = p.host.open(true);
        p.host.bind(host, 5700).unwrap();
        for score in 0..5u8 {
            p.guest.send_to(guest, &packet(2, &[score; 16])).unwrap();
        }
        assert_eq!(p.relay(), 1);
        let mut buffer = [0; 1024];
        assert_eq!(p.host.recv_from(host, &mut buffer), Ok((28, 5700)));
        assert_eq!(buffer[12], 4);
        assert_eq!(
            p.host.recv_from(host, &mut buffer),
            Err(NetError::WouldBlock)
        );
        // Scores go out 30 times a second, clocks at every frame.
        p.guest.send_to(guest, &packet(2, &[9; 16])).unwrap();
        assert_eq!(p.relay(), 0);
        p.now += ms(16);
        assert_eq!(p.relay(), 0);
        p.now += ms(17);
        assert_eq!(p.relay(), 1);
        for _ in 0..5 {
            p.guest.send_to(guest, &packet(0, &[0; 16])).unwrap();
            assert_eq!(p.relay(), 1);
            p.now += ms(8);
        }
    }

    #[test]
    fn a_song_only_one_cabinet_has_breaks_the_connection() {
        let mut p = Pair::new();
        let (host, guest) = p.connected();
        p.guest.send(guest, &pick(&[5])).unwrap();
        p.relay();
        assert_eq!(read(&mut p.host, host).unwrap(), pick(&[5]));
        assert_eq!(p.guest.send(guest, &pick(&[6])), Err(NetError::Failed));
        let ours = UnknownSong {
            song: 6,
            incoming: false,
        };
        assert_eq!(p.guest.take_unknown_song(), Some(ours));
        assert_eq!(p.guest.take_unknown_song(), None);

        let (host, guest) = p.connected();
        p.host.songs = vec![1, 5];
        p.guest.send(guest, &pick(&[9])).unwrap();
        p.relay();
        assert_eq!(read(&mut p.host, host).unwrap(), b"", "never delivered");
        let theirs = UnknownSong {
            song: 9,
            incoming: true,
        };
        assert_eq!(p.host.take_unknown_song(), Some(theirs));
        p.relay();
        assert_eq!(p.guest.peer(guest), Err(NetError::Failed));
    }

    #[test]
    fn the_handshake_is_seen_from_both_sides() {
        let mut p = Pair::new();
        let (host, _) = p.connected();
        assert!(!p.host.handshake_done());
        p.host.send(host, &packet(2, &[0])).unwrap();
        p.relay();
        assert!(p.host.handshake_done() && p.guest.handshake_done());
        p.host.begin(vec![]);
        assert!(!p.host.handshake_done());
    }

    #[test]
    fn a_wrong_use_fails() {
        let mut s = Sockets::default();
        let tcp = s.open(false);
        let udp = s.open(true);
        assert_ne!(tcp, udp);
        assert_eq!(s.accept(tcp), Err(NetError::Failed), "not listening");
        assert_eq!(s.listen(udp), Err(NetError::Failed));
        assert_eq!(s.connect(tcp, GUEST), Err(NetError::Failed), "nobody there");
        assert_eq!(s.send(tcp, b"x"), Err(NetError::Failed));
        assert_eq!(s.send_to(tcp, b"x"), Err(NetError::Failed));
        assert_eq!(s.send_to(udp, b"x"), Ok(1), "lost");
        assert_eq!(s.bind(12, 1), Err(NetError::Failed));
        s.close(tcp);
        s.close(tcp);
        assert_eq!(s.listen(tcp), Err(NetError::Failed));
    }
}
