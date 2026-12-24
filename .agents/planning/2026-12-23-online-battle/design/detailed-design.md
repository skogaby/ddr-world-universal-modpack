# Online Battle — Detailed Design

Status: Approved 2026-12-23

## 1. Overview

DDR World's "in-shop battle" pairs two cabinets on one local network for a two-song match. Each
cabinet judges its own players. The cabinets agree on a start time and exchange scores and results.
Discovery is a LAN broadcast and one cabinet must accept an incoming connection, so it doesn't work
across the internet without a VPN or port forwarding.

This design makes it work over the internet:

- **bemani-buddy** (the server) gains one WebSocket route. It pairs waiting cabinets and relays their
  battle traffic. Cabinets only ever connect *out*.
- **The modpack** (the hook DLL) replaces the network functions that the game's battle code imports
  with a virtual network carried over that WebSocket. The game's battle code, screens and rules run
  unmodified.

It also opens battle to every cabinet type, lets two game instances on one computer play each other,
and keeps the modpack's visual mods working during a battle.

Terms used below:

| Term | Meaning |
|---|---|
| LibComm | The game's cabinet-to-cabinet TCP/UDP layer |
| find-circle | The game library's LAN discovery (UDP broadcast) |
| Beacon | A cabinet's 16-byte find-circle status block: mode, flow state, style, group, side, battle switch |
| Host / guest | The LEFT / RIGHT cabinet. The host accepts the connection; the guest connects |
| Import slot | The pointer in `gamemdx.dll`'s import table through which it calls a library function |
| Virtual stream | One simulated TCP connection between the two games |
| Canonical scene | The modpack's build-independent scene number. Battle uses 45-58: 45/58 matching screen, 47/49 song select, 51 loader, 52 play, 53 loader, 54 results, 55 stage advance, 56 total results |

## 2. Detailed Requirements

### Matchmaking and play

- **R1** Two cabinets play the stock two-song battle in Single, Double or DUO (2 + 2 players), using
  the game's own screens and flow. No new game screens and no web UI.
- **R2** Cabinets are paired first come, first served.
- **R3** A pair must share: game datecode (8 digits), style, room, and protocol version, and have at
  least one song in common.
- **R4** Rooms: an optional 4-digit code. Blank is the public queue. Rooms aren't created or
  registered; equal codes match. A code isn't a password.
- **R5** The room code is typed on the pinpad from a mod-menu row, saved to `mod-config.json`, applies to
  the next search without a restart, and stays until cleared.
- **R6** Searching lasts the stock 60 s. START cancels it. Both end in a normal game.
- **R7** The search screen shows PUBLIC or the room number.
- **R8** Idle online cabinets with the same room see a "player waiting" notice at the title and mode
  select.
- **R9** During the battle song pick, only songs both cabinets have are listed.

### Reach

- **R10** Battle is available on every cabinet type, without `force_gold_cabinet` and without changing
  how the rest of the game sees the cabinet. This applies to stock LAN battle too.
- **R11** Two instances on one computer can battle each other in ONLINE mode. Stock LAN battle between
  two local instances is not supported.
- **R12** All builds the modpack supports. If a needed piece can't be found, the mod stays off with one
  warning and the game is unaffected.

### Other mods

- **R13** These are suspended for the whole battle and restored afterwards: autoplay, multiplayer bot,
  training mode, song speed, quick restart/fail, quick logout, premium free, assist tick.
- **R14** Timers run normally in battle even with `timer-freeze` on.
- **R15** Visual mods work in battle. Per-song judgement offsets and the audio clock fix work too.
- **R16** Saved per-player mod options are loaded when a player goes straight into battle.
- **R17** With `DDR_DISABLE_AUTOPLAY_MARK=1`, autoplay is allowed in battle. Its scores stay unsaved, and
  the cabinet can match only by room code, never in the public queue.

### Server

- **R18** Accept only known, enabled PCBIDs. Match ids and resume keys are random and made by the
  server. Message size, rate and connection limits apply.
- **R19** PCBIDs and real IP addresses are never sent to the opponent.
- **R20** Battle is on by default (event 97) and can be switched off in the configuration.
- **R21** `mergeddata_load` answers for all players in the match, using their highest league class.
- **R22** No database changes. Matches live in memory.
- **R23** A cabinet that loses its link may rejoin its match (section 4.6).

### Modpack configuration

- **R24** New mod `online-battle`, default OFF for the first release. Transport row: ONLINE or LAN.
- **R25** The server is the cabinet's own e-amusement server, detected automatically. An operator-only
  setting overrides it.
- **R26** `wss` when that URL is `https`, `ws` otherwise.
- **R27** In ONLINE mode, nearby LAN cabinets are ignored.

### Development

- **R28** A headless fake cabinet in bemani-buddy that queues, plays a scripted opponent, and simulates
  bad connections.
- **R29** A documented way to launch a second local game instance.

### Assumptions

- **A1** The game's own failure paths cope with a lost partner, since they already do on a LAN. Read from
  code, not tested.
- **A2** Relay delay is roughly equal in both directions, which start sync relies on (section 3.4).
- **A3** The two cabinets take similar time to load a song. The game waits 10 s for its partner at
  song start, then starts unsynchronised.
- **A4** Songs with the same code and internal name are the same song on both cabinets.

### Out of scope

Cross-version matches, match history, `battle_mode` score tagging, a web UI, more than two cabinets,
spectating, and showing the opponent's S-Marvelous count (the game's messages have no field for it).

## 3. Architecture Overview

### 3.1 The whole system

```mermaid
flowchart LR
  subgraph A["Cabinet A"]
    GA["Game battle code<br/>(unmodified)"] --> SA["Import slots"]
    SA --> VA["Virtual network"]
    VA --> LA["Link thread"]
  end
  subgraph S["bemani-buddy"]
    WS["/battle/v1 (WebSocket)"] --> LB["Lobby"]
    WS --> RL["Match relay"]
    EA["e-amusement handlers<br/>event 97, mergeddata_load"]
  end
  subgraph B["Cabinet B"]
    LB2["Link thread"] --> VB["Virtual network"]
    VB --> SB["Import slots"]
    SB --> GB["Game battle code"]
  end
  LA -- "outbound" --> WS
  LB2 -- "outbound" --> WS
```

### 3.2 Why the import table

`gamemdx.dll` calls sockets and find-circle through its import slots. A scan of eight builds
(20250805 to 20261222) shows the same 14 socket imports and the same find-circle imports, by the same
ordinals, always as plain indirect calls. Their only users are LibComm, the beacon code and
`ArkActor`. E-amusement traffic is issued from inside `libavs-win64-ea3.dll` and never passes through
these slots.

Replacing the slots gives us:

- no signatures for the transport, and no way for an inlined copy to bypass it (one of LibComm's
  liveness checks is inlined, so hooking LibComm's own functions would miss it);
- LibComm's framing, checksums, handlers and connection records working as they are, with us carrying
  opaque packets;
- no battle port opened, which is what makes two instances on one computer possible.

97 of the 103 battle network functions are identical across those builds. The other six differ only in
addresses, code layout, and one flow-state number, so one relay protocol serves every build.

### 3.3 A match from start to finish

```mermaid
sequenceDiagram
  participant A as Cabinet A
  participant S as bemani-buddy
  participant B as Cabinet B
  Note over A,B: both linked since boot, song lists sent
  A->>S: join (single, room)
  S->>A: role = host
  S-->>B: presence: 1 waiting
  B->>S: join (single, room)
  S->>B: role = guest
  S->>A: paired (common songs)
  S->>B: paired (common songs)
  B->>S: open stream
  S->>A: open stream
  Note over A,B: LibComm handshake, then each cabinet calls mergeddata_load
  Note over A,B: song pick, start sync, scores, results (opaque packets)
  A->>S: finish
  B->>S: finish
```

### 3.4 Start timing

The host picks a start time 3.1 s ahead. The guest estimates the host's clock from echoed timestamps,
assuming half the round trip each way, and starts when that estimate reaches the start time. The error
is therefore:

- half the difference between the two one-way delays, plus
- up to about one frame on each side, because packets are read once per frame.

It doesn't affect judging. It only shifts when each side's live score appears. This is the largest
unknown in the design, so the plan measures it as early as possible.

## 4. Components and Interfaces

### 4.1 bemani-buddy: crates

| Crate | Purpose |
|---|---|
| `battle-protocol` (new, library) | Control messages, relay frame codec, and the game's own packet codec (used by the fake cabinet). No I/O |
| `game-server` | New `battle` module: `lobby` (pure state machine with an injected clock), `relay`, `limits`, `ws` (axum route) |
| `battle-sim` (new, developer tool) | The headless fake cabinet |

`game-server` enables axum's `ws` feature. The route is `GET /battle/v1` on the existing listener, so no
new port is opened. The iOS build gets it as well.

### 4.2 The link protocol, version 1

One WebSocket per cabinet, open while the game runs. Text messages are JSON control messages. Binary
messages are relay frames.

**Cabinet to server**

| Message | Fields | Notes |
|---|---|---|
| `hello` | `protocol`, `pcbid`, `soft_id`, `modpack_version`, `room`, `dev_autoplay` | First message, within 5 s |
| `songs` | `songs: [[code, name_hash], ...]` | After `welcome`, and when the list changes. At most 256 KB |
| `room` | `room` | When the operator changes it |
| `join` | `style` (0/1/2), `players`, `role` (optional) | `role` is sent only when the game has already committed to one |
| `leave` | | Search cancelled or ended |
| `resume` | `match_id`, `resume_key` | After reconnecting mid-match |
| `finish` | `reason` | The game left the battle |

**Server to cabinet**

| Message | Fields | Notes |
|---|---|---|
| `welcome` | `battle_enabled`, `heartbeat_s` | |
| `role` | `role` | Immediate answer to `join` |
| `paired` | `match_id`, `resume_key`, `songs` | The common song list. `resume_key` differs per side |
| `peer` | `state`: `lost`, `back`, `left` | The partner's link state |
| `presence` | `waiting: [n, n, n]` | Waiting cabinets per style in this room, excluding the receiver |
| `error` | `code`, `message`, `fatal` | |

**Relay frames** (little-endian): `u8 kind`, `u8 0`, `u16 stream`, payload.

| Kind | Name | Payload |
|---|---|---|
| 1 | `STREAM_OPEN` | The guest's 4-byte virtual address |
| 2 | `STREAM_DATA` | Bytes |
| 3 | `STREAM_CLOSE` | none |
| 4 | `DATAGRAM` | One UDP packet |

Payloads are at most 1024 bytes; the game's largest packet is smaller. Unknown kinds and malformed
frames close the link. Unknown JSON fields are ignored, so fields can be added within version 1.

Both repositories test their codecs against an identical fixture file of example messages and frames.

### 4.3 Lobby rules

- State per link: idle, waiting (style, players, role, since), or in a match.
- On `join`, look for the longest-waiting compatible cabinet (R3). If found, the newcomer gets the
  **opposite role** and both get `paired`. Otherwise the cabinet waits as host, or in the role it asked
  for.
- A cabinet that asks for a fixed role is paired only with one that has, or can take, the other role.
  This covers a partner cancelling at the same moment: the remaining game keeps its role and waits for
  the next arrival.
- The common song list is the intersection of both lists. If it's empty, the two aren't compatible.
- A `join` with `dev_autoplay` set and no room is refused.
- A waiting entry is dropped after 75 s, on `leave`, or when its link closes.
- The lobby takes the current time as an argument, so every rule is testable without waiting.

### 4.4 Access control and limits

Who can reach it: anyone who can reach the server's existing port. No new port or host is exposed.

| Rule | Value |
|---|---|
| Identity | PCBID must exist and be enabled. Unknown PCBIDs are refused; the route never auto-registers |
| Browser requests | Refused when an `Origin` header is present |
| `hello` deadline | 5 s |
| Links | 1 per PCBID (a newer link replaces the older), 8 not yet identified per address, 256 in total |
| Control messages | 10 per second, 4 KB each (`songs` excepted) |
| Relay frames | 400 per second, 64 KB per second per link |
| Outbound queue | 256 frames. Datagrams are dropped when it's full; stream data closes the link |
| Heartbeat | Ping every 5 s. The link is dead after 15 s of silence |
| Match lifetime | 30 minutes |

A PCBID isn't a secret and isn't strong authentication. This is the same trust e-amusement requests
have today, and bemani-buddy registers unknown PCBIDs on ordinary requests. What a client can do is
limited to joining a queue and sending bounded frames to the partner it was paired with. The relay
never connects anywhere on a client's behalf. Over plain `ws` the PCBID is readable on the network,
again as in e-amusement today.

The opponent does receive the player's dancer name, area and DDR code, because the game's own packets
carry them, as on a LAN.

### 4.5 bemani-buddy: existing handlers

- **Event 97/98.** The event lists for `playerdata_load` and `mergeddata_load` gain `97` when battle is
  enabled and `98` when it isn't.
- **`mergeddata_load`.** Look up every positive `ddrcode`. League class is the highest found, and the
  advance border counts as exceeded if it is for any player. Unknown codes and guests are skipped. With
  no known player, the answer is as today (class 1). `is_exists_subscribed_user` stays true.
- The handler's comment is corrected: the game calls this only for battle.

### 4.6 Losing a link mid-match

> **Changed during implementation (2026-12-23):** streams outlive a lost link. Their frames are counted
> and sent again after a `Resync`, because the game did not reliably reconnect by itself. See `progress.md`.

1. The server tells the partner `peer: lost` and closes every virtual stream on both sides. Bytes in
   flight are gone, so pretending the stream survived would corrupt it. The game sees an ordinary
   dropped TCP connection.
2. The dropped cabinet reconnects and sends `resume`. The partner gets `peer: back`.
3. Scores (datagrams) flow again at once. The game opens a new stream itself on the results screen, if
   it needs one.

The server holds a match for **120 s** after a link drops. The game's own limit is shorter in most
phases: about 15 s on the results screen, and roughly the select time plus 40 s while waiting for a
song pick. The hold must outlast the rest of a song, because the results screen is where the game
reconnects.

What the player sees in each phase, all stock behaviour:

| Link lost during | Result |
|---|---|
| Search | Normal game |
| Song pick | Normal game |
| Play | The song continues. The results screen tries to reconnect; if that fails, no battle rank for that song |
| Results | No battle rank for that song |

### 4.7 The fake cabinet (`battle-sim`)

A command-line tool that connects like a cabinet and speaks the game's battle packets.

- Options: server URL, PCBID, style, room, song code or random, scoring rule, network conditions, and
  number of matches.
- Plays host or guest, as assigned. Echoes back the opponent's song list as its own.
- Scoring: follow the opponent's live score with an offset, or climb to a set total.
- Results: as host it answers when the game reports. As guest it reports after a set time; the game keeps
  an early report until its own song ends.
- Network conditions: delay, jitter, datagram loss, stalls, and a disconnect at a chosen phase.
- Logs each phase and an estimate of the start-time difference.
- Two of them can play each other, which is the server's end-to-end test.

### 4.8 Modpack: modules

```mermaid
flowchart TB
  OB["mods/online_battle<br/>menu rows, notices, cancel, autoplay rule"]
  BS["services/battle_session<br/>am I in a battle?"]
  BN["services/battle_net"]
  subgraph BN2["battle_net parts"]
    ST["slots: replacement functions"]
    VS["vsocket (pure)"]
    VP["vpeer (pure)"]
    CS["client state (pure)"]
    PR["protocol (pure)"]
    LK["link thread"]
  end
  IT["core/import_table"]
  SL["services/song_list_filter"]
  OB --> BN --> BN2
  ST --> IT
  OB --> SL
  BS --> OB
  BS --> OM["premium-free, timer-freeze,<br/>autoplay, visual mods"]
```

Pure files have no `crate::` imports, so the host harness can test them. A new
`scripts/validate_online_battle.sh` runs them.

### 4.9 `core/import_table`

Finds `gamemdx.dll`'s slot for a given library and ordinal by walking its import directory, and swaps it
with a checked write. All slots are found first; if any is missing, none is changed.

**When.** Inside the existing `ea3_boot` callback, where `gamemdx.dll` is mapped but has not started.
If that moment was missed, the mod reports itself unavailable for this launch, because the game creates
its discovery handle once, early in boot.

### 4.10 The virtual sockets

Sockets made while ONLINE get descriptors from a reserved positive range. Every replacement function
checks the range and passes anything else to the original.

| Function | Behaviour for a virtual socket |
|---|---|
| `socket`, `setsockopt`, `bind` | Succeed. No real port is opened |
| `listen` | Marks the listener |
| `accept` | Returns the next stream the partner opened, with the partner's virtual address; otherwise "would block" |
| `connect` | Sends `STREAM_OPEN` and succeeds at once if the match is live, else fails |
| `poll`, `get_peername` | Report the stream's state |
| `send` | Queues `STREAM_DATA`; fails if the stream is closed |
| `recv` | Returns queued bytes; "would block" (`0x80081000`) when empty; 0 once closed and drained |
| `sendto` | Queues a `DATAGRAM`; the address is ignored |
| `recvfrom` | Returns the next datagram, with the port LibComm expects |
| `close` | Sends `STREAM_CLOSE` |

- **A stream opened before the partner accepts waits in a queue**, as a real TCP backlog does. `connect`
  succeeding at once matters: the game allows only 300 *frames* to connect, which is under a second at
  360 fps.
- **Addresses.** The host copies the address it accepted into its player notice, and the guest recognises
  itself by comparing that with its own address. So both must be the same value. Each game instance picks
  a random `10.x.y.z` at boot. The address query LibComm makes at the start of a battle returns it, and
  `STREAM_OPEN` carries it. Real addresses never leave the cabinet.
- **Datagrams.** Score packets (types 2 and 3) keep only the newest and go out at most 30 times a second.
  Start-sync packets (types 0 and 1) go out as produced, up to 120 a second. A queued datagram is replaced
  by a newer one of the same type, so a slow link never builds up old scores.

### 4.11 The virtual partner

In ONLINE mode the find-circle functions are replaced too: `create` returns a private handle, and the
real broadcast is never started (R27).

- The game publishes its beacon through `write_data`, passing a pointer into its own network state. That
  gives us the beacon's address without a signature.
- The game lists partners through `node_open/next/read_*`. We return zero or one node: **a copy of our
  own beacon with the side flipped**, our own soft ID as the tag, and a non-zero address. Mode, group,
  style, flow state and battle switch are then right on every build.
- **Before pairing**, the copy's style is set to "none". The BATTLE row lights and the matching screen
  stays open, but a guest won't try to connect. **After pairing**, the real style is shown and the guest
  connects.
- **No node at all** when the link is down, battle is disabled, or the search was cancelled. The matching
  screen then ends itself through its stock "no partner" path. Cancel and link loss both use this.
- The game rebuilds its list when its callback runs. We call it from the per-frame callback on the game
  thread when the node changes, never from inside `write_data`, which the game calls with its lock held.
- Group (shown as "A") and side are written to the beacon each frame, because the game reloads the
  operator's values when its mode changes.

### 4.12 The role

The game reads its side about a second after the matching screen opens. `join` is sent when the scene
change to 45 is seen, so the answer normally arrives first. To make that certain, one detour on
`wait_local_matching_search` returns "still working" without running the original until the role is
known. If no role arrives within 10 s, the search is cancelled.

This is the only detour the transport needs. It's found by a log string that is unique on every build.

### 4.13 Cabinet gate

Battle is refused in three functions, each comparing the result of the cabinet classifier with the gold
cabinet's values: the discovery setup, the per-frame beacon update, and LibComm's start-up. On all eight
builds they contain exactly 3, 3 and 1 calls to the classifier.

Those seven calls are redirected to a small function that returns the real class when it's already gold,
and the gold value otherwise. The classifier itself is untouched, so lights, audio and every other user
see the real cabinet (R10). The functions are found by their unique strings, the call count is checked,
and all seven are patched or none.

Every cabinet type loads the same battle art, because the game picks art by file version, not by machine
type. How the screens look on 4:3 SD cabinets needs checking on hardware.

### 4.14 The link thread

- One background thread owns the WebSocket (`tungstenite`, with the same rustls setup the updater already
  ships, including on Windows 7).
- It waits on the socket with a 2 ms timeout during a match and 50 ms otherwise.
- It exchanges data with the game thread through bounded queues. The game thread never blocks on the
  network or on a lock held across I/O.
- Reconnect delays grow from 1 s to 60 s, or 1 s fixed while a match is live.
- The server URL is read from the e-amusement configuration in the `ea3_boot` hook, after the launcher's
  own override is applied. `battle/v1` is appended to its path. A server without the route answers 404;
  that is logged once and retried every 10 minutes.

### 4.15 `services/battle_session`

The one answer to "are we in a battle?".

- Begins on entry to canonical 45 from mode select. Ends on entry to any scene outside 45-58, which
  covers normal endings, every fallback to normal play, and the operator menu.
- `in_battle()`, `on_begin`, `on_end`. Suspended mods subscribe to these (R13, R14).
- Works in ONLINE and LAN mode, so LAN battles are treated the same.

| Mod | In battle |
|---|---|
| `premium-free` | Its stage-counter patch is removed, then restored. Otherwise song 1 would repeat |
| `timer-freeze` | Its patches are removed, then restored |
| `autoplay` | The panel swap is blocked unless the environment variable is set (R17) |
| Bot, training, song speed, quick restart/fail, quick logout, assist tick | They arm only in the normal scenes, so they're already inactive. Each gets an explicit check so that later changes can't enable them by accident |

### 4.16 Visual mods in battle

- **Shared scene tests.** `types/scenes.rs` gains `is_play`, `is_results`, `is_song_select`,
  `is_stage_entry` and similar, covering normal and battle scenes. Mods that test for scene 28 or 25 move
  to them, except the suspended ones.
- **Saved options (R16).** The step that applies a player's saved options at normal song select also runs
  at battle song select. The same goes for the WebUI options, video size and two-player mirroring.
- **Play-scene identity.** Background dancers and DDR SELECTION find the play scene by its class. Battle
  uses a different one, with its own field offsets and step numbers: play start is step 9 rather than 5,
  and in-song is 11 rather than 7. The lookup is extended to return which kind it found with normalised
  steps. In-place restart and seek refuse the battle kind.
- **DDR SELECTION** refuses battle deliberately today. It is enabled once its older HUDs have been checked
  against the battle HUD. If an era's HUD conflicts, that era falls back to the World HUD in battle.
- `two-player-bpl-mode` stays inactive in a real battle, as today.

### 4.17 Song filter

- The song-select list function already has a detour, privately owned by `folder-expansion`. It moves to
  a new `song_list_filter` service that both use, following the repo's one-owner rule.
- During scene 47 in ONLINE mode, songs not in the match's common list are dropped.
- Each cabinet's list comes from the game's song database, leaving out injected StepMania songs. Each
  entry is the song code plus a hash of its internal name, so two different songs that share a code don't
  match.
- **Backstop.** The game looks up the partner's pick without a null check, so an unknown song would
  probably crash it. The virtual stream therefore inspects song-pick packets (types 9 and 10). If a code
  isn't in the common list, the stream is closed instead of delivered, and the game falls back to normal
  play.

### 4.18 What the player sees

- **BATTLE row** on mode select: lit whenever the link is up and battle is enabled.
- **Matching screen:** a text line, `SEARCHING - PUBLIC` or `SEARCHING - ROOM 4821`, and `START: CANCEL`.
  Cancel is ignored for the first 2 s, and once a partner is found.
- **Touch:** `touch-controls` currently treats a tap anywhere on this screen as START, which would now
  cancel the search. That screen is removed from its tap-anywhere list while a search is running.
- **Waiting notice:** a toast at the title and mode select, once per waiting period.

### 4.19 Mod menu and configuration

Rows under `online-battle`:

| Row | Type | Applies |
|---|---|---|
| TRANSPORT | ONLINE / LAN | Next launch |
| ROOM CODE | New digit-entry row | Next search |
| WAITING NOTICES | ON / OFF | At once |

The digit-entry row is a new, reusable row kind. RIGHT starts entry; pinpad digits fill it; four digits
finish; START on an empty entry clears the code; LEFT cancels. While entry is active, the menu's own
pinpad shortcuts (0-0-0 and 1/3) are off.

Like other boot-time mods, turning `online-battle` on takes effect at the next launch, and it reports
itself active whenever its pieces were found.

## 5. Data Models

### 5.1 Modpack configuration (`mod-config.json`)

```json
"online_battle": {
  "transport": "online",
  "room": "",
  "waiting_notices": true,
  "server_url": ""
}
```

The mod owns the section and writes it whole. `room` is `""` or exactly four digits; anything else is
treated as blank, with a warning. `server_url` is operator-only and is preserved on write.

### 5.2 Server configuration (`config.toml`)

```toml
[ddr_world.battle]
enabled = true
max_links = 256
```

The section is optional; these are the defaults.

### 5.3 Server state (in memory)

```rust
struct Link    { id, pcbid, datecode, room, dev_autoplay, songs, state, limits }
enum LinkState { Idle, Waiting { style, players, role, since }, InMatch { match_id, side } }
struct Match   { id, sides: [Side; 2], songs, started }
struct Side    { link: Option<LinkId>, resume_key, lost_since: Option<Instant> }
```

`match_id` and `resume_key` are 128-bit values from the operating system's random source. Resume keys
are compared in constant time. Logs show a short PCBID prefix, never keys.

### 5.4 The game's packets

Carried opaquely by the relay. The modpack reads only the type field, and the song code in types 9
and 10. The fake cabinet implements them fully.

Header (12 bytes): `"MDX\0"`, type (u32, little-endian), total size (u16, big-endian), CRC-16
(u16, big-endian, over the packet with this field zero).

| TCP type | Message | Payload bytes |
|---|---|---|
| 0 / 1 | Player info report / notice | 56 / 120 |
| 2 / 3 | Search finished / request | 1 / 1 |
| 6 / 7 | Scene skip report / notice | 12 / 8 |
| 9 / 10 / 11 | Song pick report / notice / request | 16 / 32 / 1 |
| 12 / 13 | Start prepare / forced | 16 / 4 |
| 14 / 15 / 16 | Stage result report / notice / request | 124 / 244 / 4 |

| UDP type | Message | Payload bytes |
|---|---|---|
| 0 / 1 | Start sync report / notice | 16 / 24 |
| 2 / 3 | Score report / notice | 16 / 20 |

## 6. Error Handling

| Failure | Handling |
|---|---|
| A slot, gate call or detour target isn't found | Nothing is patched. The mod is unavailable; one warning names what is missing |
| Loaded too late for the boot-time step | Unavailable this launch; one warning |
| Server unreachable or without the route | BATTLE row off, retry in the background, no player-visible error |
| Protocol version differs | Fatal `error`. No retry this launch; the log says which side needs updating |
| PCBID unknown or disabled | Fatal `error`, retried every 10 minutes |
| No role within 10 s, or cancelled | Partner disappears; the game continues to a normal session |
| Partner cancels just as we're paired | `peer: left`. We rejoin with our role fixed and keep searching within the 60 s |
| Unknown song received | Stream closed; the game falls back to normal play |
| Malformed or oversized frame | The receiving side closes the link and logs it |
| Queue overflow | Datagrams dropped; for stream data, the link closes |
| Panic in a replacement function | Contained at the boundary. That call returns a socket error; ONLINE is disabled until the next launch |
| Server restart mid-match | `resume` is refused; the game ends the battle through its own failure paths |
| `mergeddata_load` fails | Stock behaviour: both cabinets play normally |

A panic must never cross into game code. A failure in this mod must never stop a normal game.

## 7. Testing Strategy

### bemani-buddy (automated)

- **Protocol:** round trips, malformed input, and the shared fixture file.
- **Lobby:** every rule in 4.3 with an injected clock, including simultaneous cancel and pair, fixed
  roles, expiry, rooms, version and song mismatches, and the autoplay rule.
- **Limits:** each limit at and beyond its boundary.
- **Relay end to end:** two fake cabinets over the in-process server on port 0. A full match in each
  style, a drop and resume in each phase, and a refused resume.
- **Access:** no hello, unknown PCBID, disabled machine, `Origin` present, oversized messages.
- **Handlers:** event 97/98 by configuration; `mergeddata_load` with four, mixed, unknown and guest
  players.

Timing-dependent behaviour is tested through the injected clock, not by sleeping, as the repo requires.

### Modpack (host harness)

- Virtual sockets: stream order, partial reads, close with unread data, open before accept, datagram
  replacement and rate.
- Virtual partner: node contents for each state.
- Client state: join, role, paired, cancel, lost, resume; config parsing; digit entry.
- Protocol codec against the shared fixtures; song-pick inspection.
- Scene helpers and play-step mapping.
- Signature sweep on every build for the gate call sites and the detour; import slots on every build.

### Live

| Stage | Setup | Proves |
|---|---|---|
| 1 | One game and the fake cabinet, same machine | The game completes a battle over the virtual network, as host and as guest |
| 2 | Same, with delay, jitter and drops | Tolerance, native fallbacks, start-time estimate |
| 3 | Two instances on one computer | Both screens, all three styles, song filter, rooms, cancel |
| 4 | Two sites over the internet | Real start-time difference and stability |
| 5 | Non-gold and SD cabinets | The gate, the 4:3 layout, and that lights and audio are unchanged |
| 6 | Mod matrix | Each visual mod in battle; each suspended mod inactive, then restored |

**Second local instance (R29).** Its own game folder, made as a copy-on-write clone where the file system
supports it so it takes little extra space; its own PCBID and SpiceAPI port through launcher options; and
a second test card. A script does the setup.

Stages 4 and 5 need the maintainer's hardware and network.

## Appendix A — Alternatives considered

| Alternative | Why not |
|---|---|
| Hook LibComm's own functions | Eleven signatures per build, and one liveness check is inlined, so a virtual connection would be judged dead |
| Hook the socket library's exports | They also carry e-amusement and discovery traffic |
| Separate HTTP queue and relay socket | Two lifecycles, a slower role answer, and polling for presence |
| Direct connection between cabinets (hole punching) | Fails on some networks, exposes addresses, and still needs a relay as a fallback |
| Run online battles in the normal play scene | Start sync, score exchange and results would have to be rebuilt |
| Force the gold cabinet type | Changes lights, audio and layouts |
| Pair different game versions | Technically possible, but their songs and charts differ |
| Block a pick when the partner lacks the song | Needs a new prompt on a stock screen. Filtering the list avoids it |

## Appendix B — Risks

| Risk | Mitigation |
|---|---|
| Start times drift apart on uneven connections | Measured in live stages 2 and 4, before the visual-mod work |
| One TCP link delays everything behind a lost packet | Newest-only scores, small frames. If it proves a problem, a UDP path is a later protocol version |
| A new game build changes the battle code | The sweep checks slots, gate calls and the detour. The mod turns itself off |
| Few players online | Waiting notices, room codes, and opening battle to all cabinet types |
| Strangers using a public queue | Room codes. Operators can disable machines or the feature |
| The larger visual mods take longer than expected | They come last and don't block a release |
