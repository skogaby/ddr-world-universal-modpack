//! The battle network: DDR World's two-cabinet battle without a LAN.
//!
//! The game's battle code (LibComm over `avs_net_*` sockets, partners found by
//! find-circle broadcasts) runs unmodified. In ONLINE mode the functions it calls
//! through `gamemdx`'s import table are replaced by a virtual network whose other
//! end is another cabinet, reached through one WebSocket to bemani-buddy. In LAN
//! mode only the cabinet gate is opened and everything else is stock.
//!
//! | File | Part |
//! |---|---|
//! | `protocol`, `packet` | the link's messages; what is read of the game's packets (pure) |
//! | `vsocket` | the virtual sockets (pure) |
//! | `client` | matchmaking, and what the game sees of its opponent (pure) |
//! | `engine` | the import slots, the gate, the side: what touches the game |
//! | `link` | the WebSocket thread |
//!
//! **Boot.** [`engine::install`] must run inside `ident_override`'s `ea3_boot`
//! callback: the game sets up discovery once, in `ArkActor::onInitialize`, and
//! never again. All sites (`core::battle_sites`) are found before any is changed.
//!
//! **Threads.** The game thread and the link thread share one [`client::Client`]
//! behind a mutex that is only ever held for memory operations, never for I/O.
//! find-circle's callback is made from [`tick`] on the game thread, never from
//! inside a call of the game's: it takes the lock that the game holds there.
//!
//! `mods::online_battle` drives it. Protocol and server side:
//! bemani-buddy, `crates/game-server/src/battle/`. The game's side:
//! `docs/in_shop_battle_system.md`.

pub mod client;
pub mod engine;
pub mod link;
pub mod packet;
pub mod protocol;
pub mod songs;
pub mod vsocket;

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use client::{Client, Notice, Partner};

static CLIENT: Mutex<Option<Client>> = Mutex::new(None);

/// The client, once ONLINE mode was set up. Never hold it across I/O or a call
/// into the game.
pub(crate) fn client() -> MutexGuard<'static, Option<Client>> {
    CLIENT.lock().unwrap_or_else(PoisonError::into_inner)
}

fn with<T>(f: impl FnOnce(&mut Client) -> T) -> Option<T> {
    client().as_mut().map(f)
}

/// Whether ONLINE mode runs this boot.
pub fn is_online() -> bool {
    client().is_some()
}

/// Set up the client; [`link::start`] gives it its server.
pub fn start(new: Client) {
    *client() = Some(new);
}

pub fn set_songs(songs: Vec<protocol::SongKey>) {
    with(|c| c.set_songs(songs));
}

/// Give up the search. The game goes on as a normal one.
pub fn cancel_search() {
    with(|c| {
        if c.is_searching() {
            c.cancel();
        }
    });
}

/// The game left the battle.
pub fn end(reason: &str) {
    with(|c| c.end(reason));
    engine::forget_style();
}

pub fn set_room(room: &str) {
    with(|c| c.set_room(room.to_owned()));
}

/// Where a search stands, for the status text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Offline,
    Idle,
    Searching,
    Matched,
}

pub fn status() -> Status {
    with(|c| {
        if c.is_matched() {
            Status::Matched
        } else if c.is_searching() {
            Status::Searching
        } else if c.partner(Instant::now()) == Partner::Absent {
            Status::Offline
        } else {
            Status::Idle
        }
    })
    .unwrap_or(Status::Offline)
}

/// How many others wait in our room, by style.
pub fn waiting() -> [u32; 3] {
    with(|c| c.waiting()).unwrap_or_default()
}

/// What happened since the last call (one consumer).
pub fn take_notices() -> Vec<Notice> {
    with(Client::take_notices).unwrap_or_default()
}

/// Whether songs must be left out of the wheel in the current match.
pub fn lacks_songs() -> bool {
    with(|c| c.lacks_songs()).unwrap_or(false)
}

/// Whether both cabinets have a song (`true` for all outside a match).
pub fn is_common_song(code: u32) -> bool {
    with(|c| !c.is_matched() || c.sockets.is_common_song(code)).unwrap_or(true)
}

/// Once a frame, on the game thread.
pub fn tick() {
    engine::tick();
}
