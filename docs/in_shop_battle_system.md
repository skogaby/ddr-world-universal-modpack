# In-Shop Battle (BPL Battle Mode) — How It Works, and Online Battle

How DDR World's two-cabinet "in-shop battle" works end to end: what turns it on, how cabinets
find each other, what they say to each other, what the server has to do, and how scores are
saved. §9 is how the modpack's Online Battle carries it over the internet.

**Status.** Read from the source of the decompilation (`dance-dance-decompiled-world-v2`, which
rebuilds the 20261124 `gamemdx.dll`, `ess.dll`, `arkmdx*.dll` and `libavs-win64-ea3.dll`
byte for byte, so a call missing from it is missing from the game). On 2026-12-23 whole battles
were played on 20260915, between two games and against a fake cabinet, over §9's virtual network.
The game's own LAN transport hasn't been tried.

**Conventions.**
- `gamemdx.dll` addresses are file-relative to `0x180000000` on **20261124**. Other modules are
  given as RVAs or by export name. Hook code must find everything by signature (log-string
  anchors are listed in §11), never by these numbers.
- Source paths like `src/gamemdx/Game/Network/wait_local_matching_search.cpp` are relative to
  the decompilation repository.
- Flow-state numbers (45 = the matching screen, …) are 20261124's `TransitionSequence` values,
  the same numbers the game puts on the wire. The modpack's canonical scene ids are a different
  numbering: map them through `core::scene_layout`.

**Replaces** `docs/bpl_battle_mode_research.md` (removed). §10 lists what it got wrong, and
Appendix A keeps its server-protocol notes. **Companion:** `docs/in_shop_battle_local_versus_research.md`
(the battle HUD actor and how `two_player_bpl_mode` re-hosts it in one-cabinet versus play).

---

## 1. Summary

- **It is a LAN feature.** Cabinets find each other by UDP broadcast (the `find-circle` module of
  `libavs-win64-ea3.dll`, port 5924) and then talk directly over TCP 5700 and UDP 6198/5700. No
  server brokers the match. The game never calls the server matching API that its libraries
  still contain, and in this build that API cannot reach a server anyway (§7.1).
- **The server still has two jobs:**
  1. It turns battle on: an event `eventid 97, eventtype 9999` in `playerdata_load` (and
     `mergeddata_load`) enables it, and `98` disables it.
  2. It answers `playdata_3.mergeddata_load`, which the game calls only after a match is made.
     A failure there drops both players back to normal play.
- **Who can battle:**
  - a gold cabinet (machine type 4, PC type 2–4);
  - the same matching group (A–H) on both cabinets, opposite sides (LEFT/RIGHT);
  - the same 8-digit build date;
  - the same broadcast subnet;
  - the server switch on;
  - both players picking BATTLE with the same style (Single, Double, or DUO = 2 + 2 players)
    within the matching screen's 60 s.
- **A match is two songs.** Stage 1 is the LEFT cabinet's pick, stage 2 the RIGHT cabinet's.
  Each cabinet plays and judges its own players locally. The network only agrees on a start
  time and swaps scores and results. Ranks (1st–4th) are by EX score and are only shown, never
  saved.
- **Saves are normal.** Each cabinet saves its own players through the usual per-stage
  `playerdata_save`, with `battle_mode` = 1/2/3 (single/double/DUO).
- **bemani-buddy** sends event 97 and answers `mergeddata_load` for all four players (§8).
- **Internet play:** because the protocol is only start-time sync plus scores, it tolerates
  internet delay. The modpack replaces the network below LibComm, and bemani-buddy matches and
  relays (§9). The game's own battle code does everything else.

---

## 2. The pieces

| Piece | Module | What it does |
|---|---|---|
| `CNetworkManager` | `gamemdx.dll` (`Game/Network/CNetworkManager.cpp`, `wait_local_matching_search.cpp`) | The battle session state machine: search, scene-skip sync, song sync, start sync, play sync, reconnect |
| LibComm (`TCPComm`, `UDPComm`) | `gamemdx.dll` (same files, `UDPComm.cpp`) | The cabinet-to-cabinet transport on `avs_net_*` sockets; 17 TCP message types, 4 UDP types (§6) |
| The beacon ("FPV1") | `gamemdx.dll` (`CNetworkManager.cpp`) over `find-circle` | Each cabinet broadcasts a 16-byte status block; the game filters received blocks into a partner list (§4) |
| `find-circle` | `libavs-win64-ea3.dll` (`runtime/avs-ea3/src/avs-find-circle/`) | Generic LAN peer discovery: UDP broadcast SYN/ACK, tagged nodes, a data block per node |
| Matching sequences | `gamemdx.dll` (`Game/Sequence/Entry/MatchingCautionSequence.cpp`, `SelectStyleSequence`, `SelectMusic`, `Dance/MatchingDancePlaySequence*`, `Result/`) | The battle screens and the flow between them (§5) |
| `mergeddata_load` | `ess.dll` → `arkmdx*.dll` (`arkBase3MergedDataLoad`) → `gamemdx.dll` (`entry_card_request`) | The one server call made only for battle (§7.2) |
| Dormant ESS matching | `ess.dll` (`ess_matching_*`), `arkmdx*.dll` (`arkNetworkMatching*`) | A generic server lobby API with no live network path in this build (§7.1) |
| Operator settings | `arkmdx*.dll` test mode, stored locally in `testmode-v.xml` (nvram) | `networkOptions/matching_group`, `networkOptions/matching_side`; the LOCAL MATCHING page |

### Names in the decompilation that mislead

The reconstruction's names are partly guesses. The ones that matter here:

| Decomp name | What it really is |
|---|---|
| `buffer_range_free_begin()` (`0x1801bce10`) | "A partner is visible": the partner list is not empty |
| `mdx_network_state.block` / `set_locked_key_*` | The beacon's 16-byte status block and its field setters |
| `first_part` / `second_part` | Matching group (0 = off, 1–8 = A–H) / side (0 = LEFT, 1 = RIGHT) |
| `mdx_network_state.pairing` | The beacon's battle-switch byte (byte 15) |
| `PlayFrameState::locked_key_flag` (`GameWork+0x13E`) | The server's battle switch (event 97/98) |
| `PlayFrameState::lock` (`GameWork+0xD0`) | "Battle chosen" (the modpack's `stage_records::event_mode()`; the game treats 1 and 2 alike) |
| `MatchingState::match_mode` | The network manager's step result: 0 working, 1 done, 2 cancelled, 3 failed |
| `search28` / `search_side` | This cabinet's role: 0 host (LEFT), 1 guest (RIGHT) |
| `entry_card_request()` | Starts `mergeddata_load` with the four players' DDR codes |
| `essMatching*` in `arkESSMatching.cpp` | Mostly I/O-board (P3IO/serial/USB) code. Only the `arkESSMatching*Wait` functions are matching |

---

## 3. What turns it on

### 3.1 Cabinet type (three checks)

`combined_mode()` (`0x180012e20`) combines `arkMDXGetMachineType` and `arkMDXGetPCType`:

| Machine type | PC type | `combined_mode` | Battle |
|---|---|---|---|
| 0–1 | 0–1 / 2 | 0 / 3 | no |
| 2 | 0–1 / 2 | 1 / 4 | no |
| 3 | 0–1 / 2 | 2 / 5 | no |
| **4** | **2 / 3 / 4** | **6 / 7 / 8** | **yes** |

Machine type 4 is the gold cabinet. It's checked in three places:

1. **`ArkActor::onInitialize`** (`0x1800013f0`) calls `mdx_network_init(battle)`
   (`0x1801bc3b0`) with `battle = 1` only for 6–8. With 0, no find-circle handle is created and
   no beacon is sent.
2. **`ArkActor::onUpdate`** (`0x180001560`) writes the beacon fields every frame only for 6–8.
3. **`lib_comm_init`** (`0x1801c5160`) refuses to start LibComm otherwise, logging
   `THIS MACHINE IS NOT AUTHORIZED. kind=%d`.

`combined_mode` 6–8 also changes cabinet lights, the wave bank, some layouts and course data, so
**don't fake `combined_mode` globally**. To run battle on another cabinet type, redirect the calls
in those three functions: 3, 3 and **2**. `lib_comm_init` calls it once to decide and once for the
log line, and the compiler split that function into chained unwind entries, so a search within the
entry that holds the string finds only the second.

Where the types come from:
- **With the real I/O board (`MdxHWIO`):** the board reports them.
- **With no I/O board (`MdxNOIO`):** both come from `/env/profile/soft_id_code`. If its 7th
  character (the spec letter, `MDX:x:I:…`) is `I`, machine type is 4 and PC type is 2
  (`combined_mode` 6); otherwise 3 and 1.

### 3.2 Operator settings (local)

| Setting | Values | Meaning |
|---|---|---|
| `networkOptions/matching_group/current` | 0–8 | 0 = OFF, 1–8 = groups A–H (factory 0) |
| `networkOptions/matching_side/current` | 0–1 | 0 = LEFT, 1 = RIGHT (factory 0) |

- **When they're read:** `ArkActor::onUpdate` reads them through `arkGetTestModeSettingsS32`
  whenever the ark mode changes (or is 4), and pushes them into the beacon with
  `set_locked_name_parts` (`0x1801bc830`).
- **Where they're stored:** the cabinet's `testmode-v.xml`, never the server.
- **What the side decides:** **LEFT hosts** (listens for TCP). **RIGHT is the guest**
  (connects).
- **The test menu's LOCAL MATCHING page** lists every detected machine with IP, soft ID,
  `GROUP x-SIDE` and OK/NG. A machine is OK when exactly one machine in its group has the
  opposite side and none shares its side. AVAILABLE is shown when the first row is OK.

### 3.3 The server's battle switch (event 97 / 98)

An event with `eventtype 9999` and `eventid 97` (0x61) sets `PlayFrameState::locked_key_flag`
(`GameWork+0x13E`); `eventid 98` (0x62) clears it.

**Read from:**
- every `playerdata_load` response, in `reflect_player_work` (`0x180013c30`). That includes the
  card-less "common event" load the attract loop makes in `LoadCommonEventSequence`
  (`player_data_load_request(0, true)`), so the switch is on before anyone cards in.
- the `mergeddata_load` response, in `reward_event_table_apply` (`0x180016d00`).

`event_str` is `eventid,eventtype,eventno,condition,reward,comptime,savedata`, so the entry is
`"97,9999,0,0,0,0,0"`.

**Cleared:**
- at boot (`global_work_create`);
- at the start of a credit when `arkGetNetworkStatus` isn't 5 (which appears to mean "online
  with e-amusement"). In flow state 19 (the loading step between the title screen and style
  select), that path resets the play state, clears the switch and skips the e-amusement entry.
  So offline cabinets can't battle.

While online, the switch stays set until a response carries event 98. Leaving 97 out of later
responses does **not** turn battle off; send 98 for that.

**What it gates:**
- It's the beacon's byte 15. Other cabinets ignore partners whose byte 15 is 0, so **both
  cabinets need it**.
- The title and entry screens show `MATCHING GROUP: A-LEFT, PAIRING: OK/NG` only when the group
  is set and the switch is on.
- The BATTLE row on style select needs it (§5.2).

### 3.4 Network

- **Same IPv4 broadcast domain.** Discovery is a subnet broadcast. Find-circle picks the first
  interface that has an IP and isn't link-local `169.254.x.x`.
- **Distinct IPs.** Find-circle drops packets from its own address, so two instances on one host
  can't see each other.
- **Same build date.** The partner filter is `{MDX,TDX}:*:*:*:=YYYYMMDD:FPV1`, the date being
  the first 8 digits of the soft ID's datecode, compared exactly (fallback `20230101`).
- **Ports:**

| Port | Proto | Use |
|---|---|---|
| 5924 (0x1724) | UDP broadcast | find-circle discovery (always on while the game runs) |
| 6198 (0x1836) | UDP | LibComm UDP during the search |
| 5700 (0x1644) | UDP | LibComm UDP after the match (start sync, scores) |
| 5700 (0x1644) | TCP | LibComm TCP: the host listens, the guest connects |

### 3.5 Players

Both cabinets start a credit and choose BATTLE with the **same style**, and both must reach the
matching screen (flow state 45) while the other is there.

| Style | `mode`, `kind` | Code on the wire | Players |
|---|---|---|---|
| Battle Single | 0, 0 | 0 | 1 per cabinet |
| Battle Double | 0, 1 | 1 | 1 per cabinet |
| Battle DUO ("quartet") | 1, 0 | 2 | 2 per cabinet (4 total) |

---

## 4. Discovery: the FPV1 beacon over find-circle

### 4.1 find-circle in brief

`find-circle` (`libavs-win64-ea3.dll`) is a generic LAN finder:
- each node broadcasts SYN on its subnet (periodically, and whenever its own data changes);
- peers answer with ACK;
- each node carries a text tag and a small data block;
- entries expire after `expire_limit` (160 s by default).

The game creates it with `/config/port = 5924`, `/config/nr_node = 16`, `/config/sz_data = 16`,
`/config/filter = {MDX,TDX}:-`, and the tag `<soft ID>:FPV1`.

Exports used (names from the reconstruction; the real export names are obfuscated):

| Export | Ordinal | Use |
|---|---|---|
| `XEyy2igh000061` `find_circle_create` | 98 | `mdx_network_init` |
| `XEyy2igh000062` `find_circle_destroy` | 99 | `ArkActor::onTerminate` |
| `XEyy2igh000063` `find_circle_regist_callback` | 100 | registers `mdx_config_callback` (`0x1801bc2b0`), mask 0x27 |
| `XEyy2igh000064` `find_circle_write_data` | 101 | publishes the 16-byte block (`store_locked_key` and the `set_locked_*` setters) |
| `XEyy2igh000065`–`6b` `node_open/close/next/read_addr/read_tag/read_data` | 102–108 | `collect_fpv1_entries` (`0x1801bbf90`) |

The callback rebuilds the lists on SEND/RECV/CHANGE_NODE events (mask 0x27). That includes
every time this cabinet republishes its own block, which happens on every scene change. On
TERMINATE it clears the list.

### 4.2 The 16-byte beacon block

| Bytes | Field | Written by | Values |
|---|---|---|---|
| 0–3 | ark mode | `set_locked_key_id` (`0x1801bc930`), every frame in `ArkActor::onUpdate` | 3 = in game (partners must be 3); 4 = operator/test mode |
| 4–7 | flow state | `set_locked_key_state` (`0x1801bca20`), from `TransitionSequence::onInitialize` / `endSequence` | 45 (0x2d) = on the matching screen |
| 8–11 | battle style code | `set_locked_key_mode` (`0x1801bcc00`) at search start | 0/1/2 (§3.5); -1 none |
| 12 | group | `set_locked_name_parts` | 0 off, 1–8 = A–H |
| 13 | side | `set_locked_name_parts` | 0 LEFT, 1 RIGHT |
| 14 | "a TCP connection is active" | `set_locked_key_byte` (`0x1801bcd20`) via `update_locked_key` | 0/1 (informational) |
| 15 | battle switch | `set_locked_key_last_byte` (`0x1801bcb10`), every frame from `locked_key_flag` | 0/1 |

Changes are republished at once (`store_locked_key`, `0x1801bc730`). In some states (test
mode, or in game with the switch on and no connection) the block is also force-republished
every ~120 updates.

### 4.3 The partner list

`collect_fpv1_entries` reads every node whose tag passes the date filter. Each node becomes a
`MachineEntry`: address, soft ID (the tag up to `:FP`), and the data block. Every node goes into
the full list used by the test menu. **It's a partner** when:

```
address != 0  &&  byte15 (battle switch) != 0  &&  bytes0-3 (ark mode) == 3
&&  byte12 (group) != 0  &&  byte12 == my group  &&  byte13 (side) != my side
```

"A partner is visible" means this list isn't empty. During the search the guest connects only
to a partner that also has **style code = mine** and **flow state = 45** (§5.5).

---

## 5. In-game flow

### 5.1 Attract and entry

- With the group set and the switch on, the title, pre-entry and entry screens show
  `MATCHING GROUP: <A-H>-<LEFT|RIGHT>, PAIRING: OK|NG` (OK when a partner is visible).
- The payment window shows `scpawi_info_battle_text` once battle is chosen.

### 5.2 Style select (`SelectStyleSequence::onUpdate`, `0x1800b09e0`)

- **The BATTLE row** is lit (`scmo_change_battle_on`, `scmo_change_battle_info_text`) when
  group ≠ 0, the switch is on, and a partner is visible. Otherwise it shows
  `scmo_change_battle_off` / `scmo_nothing_partner_text`. The three styles are the
  `battle_single`, `battle_double` and `battle_duo` panels (`vo_battle_style_*` voices).
- **Choosing battle** sets `GameWork+0xD0 = 1`, logs `Start BPL BATTLE MODE` and switches the
  BGM to `bgm_bpl`.
- **If the partner disappears while battle is selected**, the screen drops back to mode select.

Earlier live tests (from the replaced doc):
- forcing group/side/switch in memory makes the option appear;
- forcing "partner visible" shows its full graphic;
- the mode can't be entered without the network session behind it.

### 5.3 The flow chain (20261124 flow states)

```
21 SelectStyleSequence ─(battle chosen)─► 45 MatchingCautionSequence(false)  matching screen: search + server load
                         │ no match / failure ─► 25 normal path (network shut down, then normal song select; "Change NORMAL MODE")
                         ▼
                        46 Loading
                         ▼
              ┌──────── stage 1 only ────────┐
              │ 47 SelectMusicSequence(1)     │  each cabinet picks its song; picks swapped
              │   sync failed ─► 55 Loading ─► 56 MatchingCautionSequence(true) ─► 25 normal play
              └───────────────────────────────┘
                         ▼
                        48 SelectMusicSequence(kind, a, b)  shows this stage's song; scene-skip sync
                        49 Loading
                        50 MatchingDancePlaySequence        start sync, live scores, results
                        51 Loading
                        52 ResultSequence                   reconnect, results swap, battle rank
                         ├─ stage 1 ─► 53 WaitSequence (stage++) ─► 46 ─► 48 …
                         └─ stage 2 ─► 54 TotalResultSequence ─► 33 (normal end of game)
```

- **Stage songs.** Stage *n* uses the song the cabinet with client id *n* decided:
  `matching_manager.tables[stage]->music[stage]`, read in `transition_sequence_create_next_sequence`
  (`0x18002df70`). Client 0 is the host (LEFT), so stage 1 is LEFT's pick and stage 2 is
  RIGHT's.
- **What battle turns off or changes:**
  - extra stages, Galaxy Brave progress and the rival panel are off;
  - EX score is always shown (`ex_score_shown`, `0x1801eb240`);
  - the results/total-results/logout chain and headers are the BPL ones
    (`in_shop_battle_local_versus_research.md` §1.1).

### 5.4 The matching screen (`MatchingCautionSequence`, `0x1800a6b30`; its child `0x1800a7450`)

The child actor runs these steps:

1. Waits 1 s, then starts a 60 s countdown (`TimerActor(60, …)`).
2. Builds a record per entered player (DDR code, dancer name, area, a display value) and calls
   `start_local_matching_search(mode, kind, records)` (`0x1801bdf90`). That starts LibComm on UDP
   6198 and the search (§5.5).
3. Waits for the network manager's result: 1 = matched, 2/3 = failed.
4. **Once matched**, takes the ARK network lock and reads all four players back with
   `get_player_info`. It then calls `entry_card_request(mode, kind, code0..code3)`
   (`0x18001e960`), which issues `mergeddata_load` with `is_matching = 1`.
5. Waits for the reply. Result 0 → `reward_event_table_apply` (session unlocks, league class,
   subscriber flag, events 97/98). Anything else → failure.
6. Starts the scene-skip sync so both cabinets leave together, then runs the normal rival loads
   (P1, P2) and hiscore load, bounded by `TIMEOUT_CAUTION` (default 60000 ms).

It aborts if:
- the countdown ends;
- the partner list goes empty (checked every frame while searching);
- the search fails;
- `mergeddata_load` fails.

On abort the parent logs `SSTYLE / Change NORMAL MODE`, clears `GameWork+0xD0`, shows the
`no_matching_usr` banner, still does the rival/hiscore loads, and continues as a normal game.

### 5.5 The LibComm search (`wait_local_matching_search`, `0x1801c08e0`)

The role comes from the side, read at the third step of the search, about a second after the
matching screen opens:

| Host (LEFT, client 0) | Guest (RIGHT, client 1) |
|---|---|
| Accepts on TCP 5700. Re-arms every 2 s and resets the cycle after 10 s, repeating while the screen lasts | Every frame, scans the partner list for an entry with the same style and flow state 45, and `tcpcomm_connect`s to its address (TCP 5700). 30 s without a connection is an error |
| On a connection, waits for the guest's `PlayerInfoReport`, assigns free player indices 0–3, sends `PlayerInfoNotice` (both cabinets' IPs and player entries; **the host sends its own LAN IP**) | Sends `PlayerInfoReport` (its players), resending every 1 s until the notice arrives |
| Sends `MatchingSearchFinishNotice`, closes the listening socket | Asks for the finish notice (`…NoticeRequest`) with growing intervals until it arrives |
| Moves UDP to 5700; search done | Moves UDP to 5700; search done |

Three errors fail the search (result 3). The screen's quit flag cancels it (result 2).

### 5.6 Song pick (stage 1; `SelectMusicSequence`, `0x1800fc460`)

- **What's sent:** each cabinet's player decides a song. The cabinet calls
  `start_decided_music_sync` (`0x1801be220`) with `{music id, chart, tick count}`.
- **The exchange** (`wait_decided_music_sync`, `0x1801c1e30`): the guest sends its pick
  (`DecidedMusicReport`) every 2 s and asks for the result (`DecidedMusicNoticeRequest`) every
  1 s. The host waits until both picks are set and sends `DecidedMusicNotice` with both.
- **If it fails**, the game switches to normal play (flow 55 → 56 → normal song select).
- **Chart availability in battle** uses the session unlocks from `mergeddata_load`
  (`frame_chart_flag_bit`) and a fixed licence state. It doesn't use each player's own unlocks
  (`element_state_gate`, `0x1801b4640`; `ddr/Player/Option.cpp`).

### 5.7 Play (`MatchingDancePlaySequence::onUpdate`, `0x180061cc0`)

**Start sync** (`network_manager_wait_music_start_sync`, `0x1801c24a0`):
- The guest sends `MusicStartSyncReport` (UDP) every frame.
- Once it has a clock sample, the host sends `MusicStartSyncNotice` (UDP) every frame, picks
  `start = now + 3100 ms`, and sends `MusicStartSyncNoticePrepare` (TCP) with it. At that time it
  sends `MusicStartSyncNoticeForced` (TCP) and starts.
- The guest estimates the host clock as `host_time + time since receipt + ½ measured delay` and
  starts when that passes the start time.

**Playing sync** (`network_manager_wait_music_playing_sync`, `0x1801c2a50`):
- Every frame the guest sends `ScoreReport` (UDP, its two players' scores) and the host sends
  `ScoreNotice` (UDP, all four). The game keeps the highest value it has seen.
- After the song the host collects the guest's `StageResultReport` (TCP) and sends
  `StageResultNotice`.

`MatchingBattleFrameActor` draws the live boards from these scores (companion doc).

### 5.8 Results (`ResultSequence::onUpdate`, `0x1800bbf10`)

1. Each entered player is saved as usual (`SavePlayerDataActor`, §7.3).
2. **Only if the playing sync failed or was cancelled,** `start_reconnect(stage, records)`
   (`0x1801be530`) rebuilds the TCP link: the host accepts again and the guest connects again
   (`network_manager_wait_reconnect`, `0x1801c34d0`), and the stage results are swapped. Banners:
   `matching_reconnect_usr` → `matching_success_usr` / `matching_fail_usr`. Don't count on it: with
   the opponent back after a connection lost during a song, one live run showed no attempt at all.
3. After 5 s, if that worked, each local player gets `battle_rank` (`0x1801be860`):
   - ranks are by EX score among all players whose records arrived; ties share a rank;
   - if any record is missing, the rank is -1 and none is shown;
   - display: `scre_rank_1st` … `scre_rank_4th`, and `loop_bpl_rank` on the total result.
4. After 15 s the reconnect is abandoned.

### 5.9 Failure handling

| Failure | Result |
|---|---|
| No partner / countdown over / search failed / `mergeddata_load` failed | Normal game from song select; nothing is lost |
| Song-pick sync failed | Normal game from song select (flow 55/56) |
| Start sync failed | Song starts unsynchronised (companion doc: "FAILED TO MUSIC START SYNC") |
| Reconnect failed on results | `matching_fail_usr`; no battle rank for that stage |
| A TCP link silent for 60000 polls | Closed by `tcpcomm_polling` |

---

## 6. Wire protocol (LibComm)

### 6.1 Framing

Every TCP and UDP message is one packet:

```
+0  tag[4]     "MDX\0"
+4  u32 type   (host byte order; the receiver looks up "MDX"+type)
+8  u16 size   (big-endian; whole packet including this 12-byte header)
+10 u16 crc    (big-endian; avs_crc16 of the whole packet with this field 0)
+12 payload    (TCP ≤ 0x1F0 bytes, UDP ≤ 0x3F4)
```

- **TCP** is a byte stream cut into packets (`am_packet_extract_tcp`). An unknown type closes
  the connection.
- **UDP** packets are dropped unless the sender's port equals the receiver's UDP port
  (`different port`). **Handlers ignore the sender's address.**

### 6.2 TCP message types (registered by `tcpcomm_init`, `0x1801c5f70`)

| Type | Message | Direction | When |
|---|---|---|---|
| 0 | `PlayerInfoReport` | guest → host | search |
| 1 | `PlayerInfoNotice` | host → guest | search (both cabinets' IPs + players) |
| 2 | `MatchingSearchFinishNotice` | host → guest | search done |
| 3 | `MatchingSearchFinishNoticeRequest` | guest → host | search (retry) |
| 4 / 5 | `KeepAliveRequest` / `Reply` | either | a request is answered with a reply, but the game never sends one |
| 6 / 7 | `SceneSkipReport` / `Notice` | guest → host / host → guest | leaving a screen together |
| 8 | `DecidedRuleNotice` | host → guest | the handler only logs it; the game never sends it |
| 9 / 10 / 11 | `DecidedMusicReport` / `Notice` / `NoticeRequest` | guest → host / host → guest / guest → host | song pick |
| 12 / 13 | `MusicStartSyncNoticePrepare` / `Forced` | host → guest | song start |
| 14 / 15 / 16 | `StageResultReport` / `Notice` / `NoticeRequest` | guest → host / host → guest / guest → host | end of song, results |

### 6.3 UDP message types

| Type | Message | Size | Direction | Rate |
|---|---|---|---|---|
| 0 | `MusicStartSyncReport` `{stage, client, time}` | 16 | guest → host | every frame during start sync |
| 1 | `MusicStartSyncNotice` `{stage, guest clock estimate, host clock}` | 24 | host → guest | every frame during start sync |
| 2 | `ScoreReport` `{stage, client, score[2]}` | 16 | guest → host | every frame during play |
| 3 | `ScoreNotice` `{stage, score[2][2]}` | 20 | host → guest | every frame during play |

**Traffic:** about 30 bytes per frame each way during a song (≈2 KB/s at 60 fps, ≈4 KB/s at
120), plus a few dozen small TCP messages per stage.

### 6.4 Socket calls (`libavs-win64.dll` exports)

LibComm uses `avs_net_socket` (`XCnbrep7000079`), `setsockopt` (`…7a`), `bind` (`…7c`),
`connect` (`…7d`), `listen` (`…7e`, backlog 32), `accept` (`…7f`), `close` (`…80`), `send`
(`…82`), `sendto` (`…83`), `recv` (`…86`), `recvfrom` (`…87`), `poll`, `get_peername` and
`avs_net_ctrl` (`…76`; interfaces, masks, broadcast addresses). Sockets are non-blocking; "would
block" is `0x80081000`. The same exports also carry e-amusement HTTP and find-circle traffic.

---

## 7. The server side

### 7.1 Not involved: the dormant ESS matching API

`ess.dll` exports a generic lobby service, wrapped by `arkmdx*.dll`:

| `ess.dll` | RVA | `arkmdx` wrapper | What it does |
|---|---|---|---|
| `ess_matching_request` | 0x148c0 | `arkNetworkMatchingRequest` | Join or host a lobby: player id, game kind, up to 8 wanted players, wait time, 3 game-defined values. Answer: host/guest, lobby id, 2 values |
| `ess_matching_request_wait` | 0x14ac0 | `arkNetworkMatchingRequestWait` | Poll the request |
| `ess_matching_query` / `_wait` | 0x14ce0 / 0x14de0 | `arkNetworkMatchingQuery` / `QueryWait` | Poll the lobby: wait / finish / timeout / error, wait ms, up to 8 entries + 8 names |
| `ess_matching_reset_wait` | 0x14740 | `arkNetworkMatchingResetWait` | Wait out whichever is pending |

It's the same shape as e-amusement's `matching_request` / `matching_wait` that bemaniutils
implements for Metal Gear Arcade (`bemani/backend/mga/mga.py`). **In 20261124 it is a shell:**
- **No network path.** The request and query threads only wait on a status that nothing ever
  sends. The code that would have sent the request was compiled out of `ess.dll` (the
  reconstruction's `src/ess/src/private/sys/vanished_sys_matching.cpp`).
- **No server module.** `ess` registers only `eventlog_3`, `playdata_3`, `wordcheck_3` and
  `system_3`.
- **No XML.** Neither `ess.dll` nor any other module of the install contains the field names
  such a request would need (`joinip`, `hostip_g`, `matchlist`, `prwtime`, `matchgrp`, …).
- **Never called.** `gamemdx.dll` looks up all five `arkNetworkMatching*` functions at boot
  (`ArkEntryLoader`) and never calls them. Likewise `arkNetworkGetLocationConnectList`
  (`system_3.getlocationiplist`).
- **Calling it would hang.** The background thread would spin forever and the wait would report
  "in progress" forever, blocking any later matching call.

### 7.2 Needed: event 97 and `playdata_3.mergeddata_load`

**Event 97** (§3.3): include `"97,9999,0,0,0,0,0"` in `playerdata_load` responses, including
the card-less attract load (any one response sets the switch; `98` clears it).
`mergeddata_load` may carry it too.

**`mergeddata_load`** (`ess.dll` `ess_base3_mergeddata_load_request` 0x19b20 / `_wait` 0x19d50;
XML in `sys_mergeddata_load_sender`/`_receiver`). Called only from the matching screen (§5.4).

Request (`<playdata_3 method="mergeddata_load">`):

| Node | Type | Content |
|---|---|---|
| `client_key` | str | fixed GUID |
| `retrycnt` | u32 | retry count |
| `data/is_matching` | bool | always 1 |
| `data/mode` | s32 | 0 = one player side, 1 = DUO |
| `data/style` | s32 | 0 = single, 1 = double |
| `data/country`, `region`, `customercode`, `companycode`, `locationid`, `pcbid` | str | from the facility info |
| `data/player_list/ddrcode` | s32 | one node per player on **both** cabinets (up to 4; negative codes left out; guests may send 0) |

Response:

| Node | Type | Effect in battle |
|---|---|---|
| `result` | s32 | **must be 0**, otherwise battle is cancelled and both play normally |
| `league_class` | s32 | one league class for the session; opens league-gated songs (gates 11–14) |
| `is_advance_border_exceeded` | bool | opens the upper league tiers (the "full" flag) |
| `is_exists_subscribed_user` | bool | opens subscriber-only songs for everyone (gate 16) |
| `event` (≤1024) `{eventid, eventtype, eventno, condition, reward: s32; comptime, savedata: u64}` | | the session's unlocks: the game clears its play-state lists first, then applies these to the whole session (and 97/98 toggle the switch) |

### 7.3 Score saves

- **Same path as normal play.** Each cabinet saves **its own players** through the normal
  per-stage `playdata_3.playerdata_save` (`SavePlayerDataActor` on the result screen). Nothing is
  saved for the other cabinet's players.
- **`battle_mode`** (`data/battle_mode`): 0 normal, **1 battle single, 2 battle double, 3 battle
  DUO**. The first save after card-in always sends 4.
- **Select time** (`selection_time`, `tdiff`, `frame_timer_value`) is recorded only for the stage
  this cabinet picked (LEFT stage 1, RIGHT stage 2) and is 0 for the other.
- **Battle rank is never sent.**
- No extra-stage or Galaxy Brave progress is possible in battle (§5.3).

---

## 8. bemani-buddy

- `playerdata_load` and `mergeddata_load` carry event 97 when `[ddr_world.battle]` is enabled, 98
  otherwise.
- `mergeddata_load` looks at every positive `ddrcode`: the league class is the highest found.
- `/battle/v1` is the WebSocket for online battle (`crates/game-server/src/battle/`; wire format in
  `crates/battle-protocol`; `crates/battle-sim` is a fake cabinet to test against).

---

## 9. Online battle

Design and decisions: `.agents/planning/2026-12-23-online-battle/`. Code:
`src/services/battle_net/`, `src/mods/online_battle/`.

- **Where it cuts in.** `gamemdx`'s import slots for 14 socket functions and 10 find-circle
  functions (§6.4, §4.1; imported by ordinal, the same on every build). LibComm and the matching code
  run unmodified. Hooking LibComm's own functions wouldn't do: its liveness check is inlined into the
  callers. The slots carry nothing else, since e-amusement and find-circle traffic is made inside
  `libavs-win64-ea3.dll`.
- **Discovery** is one virtual node: this cabinet's own beacon with the side flipped, so that ark
  mode, group, switch and flow state are right on every build. Before pairing its style is "none"
  (the BATTLE row lights, nobody connects). No node at all ends the matching screen, which is how
  cancelling works. The game registers a callback for changes; it must not be called from within
  `write_data`, where the game holds the lock it takes.
- **The side.** The search publishes its style in its second step and reads its side in the third,
  for good. A detour on `wait_local_matching_search` starts the server's search between the two and
  holds the game until the role is known.
- **Addresses.** The guest finds itself in the host's notice by comparing addresses, so the host's
  `accept` must report the address that the guest's `avs_net_ctrl(0)` returned. Both are made up.
- **Connections** have to be made at once: the game allows 300 *frames*.
- **Streams outlive a lost link.** Their frames are counted, and what was on the way is sent again
  once the link is back. The game is silent on TCP during a song, so it doesn't notice.
- **Unknown songs.** Only the code crosses the wire, and the play scene doesn't check the song record
  for null. Songs that aren't common to both (code and basename) leave the wheel, and a pick that
  names one anyway breaks the connection instead of being delivered.
- **Limits that stay:** two cabinets, two songs, the same style and build date on both sides.
- **Start difference:** the guest compensates half of the measured round trip. Against the simulator
  the songs started about 30 ms apart as it measures it, on a local link as with 60 ms of delay.

---

## 10. Corrections to the replaced `bpl_battle_mode_research.md`

| It said | Actually (20261124) |
|---|---|
| Discovery is UDP broadcast on port 6198 | Discovery is find-circle on **UDP 5924**. LibComm UDP is 6198 during the search and 5700 after; **TCP is 5700** |
| `matching_side` is 1 or 2 | **0 = LEFT, 1 = RIGHT** (max 1); `matching_group` 0–8 = OFF, A–H |
| The server is a matchmaking broker (ESS matching request/query/finish, NAT traversal, `/coin/match` billing) | No such code path in this build (§7.1): no `joinip`/`hostip_g`/`matchlist`/`prwtime` strings in any module, no `/coin/match`, no registered module, and the game never calls the API. The real server needs are event 97 and `mergeddata_load` (§7.2). Appendix A keeps the old claims in case they describe an older build |
| Passing 1 to `FUN_1801a4b00` removes the hardware gate | That is only one of three checks. `lib_comm_init` and the beacon writes in `ArkActor::onUpdate` check `combined_mode` too (§3.1) |
| Partner availability is a LibComm search on 6198 | It's the find-circle partner list filtered as in §4.3 |

---

## 11. Reference

### 11.1 `gamemdx.dll` (20261124, file-relative)

| Address | Function |
|---|---|
| `0x1800013f0` / `0x180001560` | `ArkActor::onInitialize` / `onUpdate` (network init; beacon writes; group/side) |
| `0x180012e20` | `combined_mode` |
| `0x180013c30` | `reflect_player_work` (events from `playerdata_load`, incl. 97/98) |
| `0x180016d00` | `reward_event_table_apply` (events from `mergeddata_load`) |
| `0x18001b8e0` / `0x18001ba00` | `player_data_load_request` / `_poll` |
| `0x18001e960` | `entry_card_request` (starts `mergeddata_load`) |
| `0x18002d4f0` / `0x18002d970` | `TransitionSequence::onInitialize` / `endSequence` (beacon flow state) |
| `0x18002dad0` / `0x18002df70` | `flow_next_state` / `transition_sequence_create_next_sequence` |
| `0x180061cc0` | `MatchingDancePlaySequence::onUpdate` |
| `0x180072db0` | `MatchingBattleFrameActor::onUpdate` |
| `0x1800a6b30` / `0x1800a72f0` / `0x1800a7450` | `MatchingCautionSequence::onUpdate` / `onReceiveMessage` / its child actor's `onUpdate` |
| `0x1800b09e0` | `SelectStyleSequence::onUpdate` |
| `0x1800b4590` | `LoadCommonEventSequence::onUpdate` |
| `0x1800bbf10` | `ResultSequence::onUpdate` |
| `0x1800fc460` | `SelectMusicSequence::onUpdate` |
| `0x1801b4640` | `element_state_gate` (song/chart availability, battle branches) |
| `0x1801bbf90` / `0x1801bc2b0` | `collect_fpv1_entries` / `mdx_config_callback` |
| `0x1801bc3b0` | `mdx_network_init` |
| `0x1801bc610` / `0x1801bc6d0` / `0x1801bc730` | `update_locked_key` / `copy_locked_list` / `store_locked_key` |
| `0x1801bc830` | `set_locked_name_parts` (group, side) |
| `0x1801bc930` / `0x1801bca20` / `0x1801bcb10` / `0x1801bcc00` / `0x1801bcd20` | beacon setters: ark mode / flow state / switch / style / connection byte |
| `0x1801bce10` | "partner visible" (`buffer_range_free_begin`) |
| `0x1801bd940` / `0x1801bdc20` / `0x1801bdd50` | `network_manager_on_initialize` / `_update` / `_on_terminate` |
| `0x1801bdf90` | `start_local_matching_search` |
| `0x1801be120` / `0x1801be220` / `0x1801be530` | `start_scene_skip_sync` / `start_decided_music_sync` / `start_reconnect` |
| `0x1801be770` / `0x1801be860` | `get_player_info` / `battle_rank` |
| `0x1801c08e0` | `wait_local_matching_search` |
| `0x1801c1a40` / `0x1801c1e30` / `0x1801c24a0` / `0x1801c2a50` / `0x1801c34d0` | waits: scene skip / decided music / music start / music playing / reconnect |
| `0x1801c5160` / `0x1801c5550` / `0x1801c5600` | `lib_comm_init` / `lib_comm_start` / `lib_comm_finish` |
| `0x1801c5f70` / `0x1801c6310` / `0x1801c6b40` / `0x1801c6c50` / `0x1801c6ef0` | `tcpcomm_init` / `_polling` / `_connect` / `_get_connect_status` / `_accept` |
| `0x1801c7200` / `0x1801c7240` / `0x1801c74e0` / `0x1801c7560` / `0x1801c7710` | `comm_socket_close` / `tcpcomm_close` / `_is_active_connection` / `tcp_comm_regist_recv_func` / `tcpcomm_send` |
| `0x1801c8410` / `0x1801c85f0` / `0x1801c8790` / `0x1801c8a80` | `udp_comm_init` / `udpcomm_send_to` / `udp_comm_polling` / `udp_comm_regist_recv_func` |
| `0x1801de2c0` / `0x1801df500` / `0x1801eb240` | `global_work_create` / `frame_lock_blocks` (battle chosen) / `ex_score_shown` |

### 11.2 Signature anchors (unique strings in 20261124 `gamemdx.dll`)

| String | Leads to |
|---|---|
| `{MDX,TDX}:*:*:*:=%s:FPV1` | `collect_fpv1_entries` |
| `%s:FPV1`, `{MDX,TDX}:-` | `mdx_network_init` (and the config property builder) |
| `THIS MACHINE IS NOT AUTHORIZED. kind=%d` | `lib_comm_init` |
| `CNetworkManager::StartLocalMatchingSearch` | `start_local_matching_search` |
| `E_SUBSTEP_LOCAL_MATCHING_SEARCH_GUEST_CONNECT ERROR. count=%d` | `wait_local_matching_search` |
| `LibComm::TCPComm::Connect` / `::Accept` / `::Send` / `::Close` / `::GetConnectStatus` / `::IsActiveConnection` / `::Polling` | the matching `tcpcomm_*` functions |
| `LibComm::UDPComm::SendTo` / `::Polling` / `::RegistRecvFunc` | the matching `udpcomm_*` functions |
| `CNetworkManager::WaitMusicStartSync` | `network_manager_wait_music_start_sync` |
| `networkOptions/matching_group/current` | `ArkActor::onUpdate` (then the `set_locked_name_parts` call) |
| `MATCHING GROUP: %s, `, `PAIRING: OK` | title / entry status text |
| `scmo_change_battle_on` | `SelectStyleSequence::onUpdate` |
| `Change NORMAL MODE` | the matching screen's fallback |
| `TIMEOUT_CAUTION` | the matching screen's child actor |

### 11.3 Other modules

| Module | Item |
|---|---|
| `ess.dll` | `ess_base3_mergeddata_load_request` 0x19b20, `_wait` 0x19d50; dormant `ess_matching_*` 0x14740–0x14de0 |
| `arkmdx*.dll` | `arkBase3MergedDataLoad` (ord 51) / `Wait` (52); dormant `arkNetworkMatching*` (ords 266–270); `arkMDXGetMachineType` / `arkMDXGetPCType`; `arkGetTestModeSettingsS32` |
| `libavs-win64-ea3.dll` | find-circle exports `XEyy2igh000061`–`6d` (ords 98–110) |
| `libavs-win64.dll` | `avs_net_*` exports `XCnbrep7000076`–`87` (§6.4) |

---

## Appendix A — Server-protocol notes from the replaced doc (not in 20261124)

The replaced `bpl_battle_mode_research.md` described an e-amusement matching protocol, with
which build it came from unrecorded. **None of its strings exist in the 20261124 binaries**, and
the game doesn't call the matching API. It's kept here in case an older `ess.dll` has it. The
shape matches bemaniutils' MGA `matching_request` / `matching_wait`.

- **request** → `data/{matchtyp, matchgrp, matchflg, waituser, waittime, joinip, joinport,
  localip, localport, dataid, gamekind, locationid, lineid, locationcountry, locationregion}`;
  reply `{hostid, result, hostip_g, hostip_l, hostport_g, hostport_l}`.
- **query** → `data/{hostid, locationid, lineid}`; reply `{result, prwtime, matchlist/record_num,
  matchlist/record{pcbid, statusflg, matchgrp, hostid, jointime, connip_g, connport_g, connip_l,
  connport_l}}` (≤ 8 records).
- **finish** → `data/{hostid, locationid, lineid}`; reply `{result}`.
- It claimed the client chose global vs local addresses by comparing `hostip_g` with its own IP,
  and fired `/coin/match` billing once matched.
