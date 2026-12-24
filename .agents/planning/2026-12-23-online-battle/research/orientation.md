# Orientation

Date: 2026-12-23. What the code says, and where it changes the plan in
`docs/in_shop_battle_system.md` section 9 (called "the doc" below).

Game sources are cited relative to the `dance-dance-decompiled-world` repository (build 20261124).
Everything here comes from reading code or binaries. Nothing has been run on a cabinet.

## 1. The doc's overall approach holds

Read against `src/gamemdx/Game/Network/{CNetworkManager,wait_local_matching_search,UDPComm}.cpp`,
`Sequence/Entry/MatchingCautionSequence.cpp`, `Sequence/Dance/sequence__dance__MatchingDancePlaySequence_1.cpp`
and `Sequence/Result/sequence__result__ResultSequence.cpp`:

- Judging is local. Only the start time, scores and results cross the network.
- Start sync estimates the round trip from echoed clocks and starts 3.1 s ahead (`0xc1c` ms).
- Every network failure has a native fallback to normal play.

## 2. Corrections to the doc

| The doc says | The code says | Effect |
|---|---|---|
| `tcpcomm_accept` can return "a placeholder IP" (9.6 step 5) | The host copies the accepted address into `PlayerInfoNotice.ip[1]`. The guest compares it with its **own** LibComm address and only then sets its client id (`receive_player_info_notice`). With a placeholder the id stays -1, and every later step refuses with "Called without matching search" | The address the host sees must be the one the guest believes it has |
| Hooking `tcpcomm_is_active_connection` covers the liveness check | The check is **inlined** into the `PlayerInfoNotice` send (`SendToTargetNotice`). It looks the id up in the game's own connection map | A virtual id outside 1-32 fails there and the host drops the guest. The doc's function-level hook list doesn't work as written |
| Hooking `avs_net_*` means filtering out e-amusement and find-circle traffic | True for the exports, not for **`gamemdx.dll`'s own import slots**. Every socket call in `gamemdx` source is in `Game/Network/`. E-amusement and find-circle traffic is issued from `libavs-win64-ea3.dll`, not through these slots | See section 3 |

## 3. A better seam: `gamemdx.dll`'s import table

Scan of all eight `gamemdx.dll` builds at hand (20250805, 20260224, 20260721, 20260825, 20260915,
20261027, 20261124, 20261222):

- `libavs-win64.dll` and `libavs-win64-ea3.dll` are imported by ordinal.
- The socket imports and the find-circle imports are the same set in every build, with the same
  number of using functions per import.
- Most socket imports are used by one or two functions (`close` is the exception, with 11).

So the whole battle network can be replaced by swapping those import slots for our own functions:

- **Sockets** (`socket`, `setsockopt`, `bind`, `listen`, `accept`, `connect`, `poll`, `get_peername`,
  `send`, `recv`, `sendto`, `recvfrom`, `close`): a small virtual socket layer.
- **Find-circle** (`create`, `destroy`, `regist_callback`, `write_data`, `node_open/close/next`,
  `read_addr/tag/data`): a virtual peer list.

Advantages over hooking LibComm functions:

- No signatures are needed for the transport, and inlining can't bypass it.
- LibComm keeps its own connection map, handlers, framing and checksums. We carry opaque packets.
- The partner entry goes through the game's own filter and its own vector code, so we never touch
  a game-owned vector.
- The game's behaviour is visible in source: non-blocking calls, "would block" = `0x80081000`,
  `recv` returning 0 = closed, connect result via `poll` event 4.

Timing: the find-circle handle is created in `ArkActor::onInitialize`, early in boot.
`ident_override::on_ea3_boot` already runs callbacks when `gamemdx` is mapped but hasn't started,
which is the right moment to swap the slots and patch the cabinet gate.

## 4. Cabinet types

`combined_mode()` is used in about 20 places. The battle path is **gated** in only three:

1. `ArkActor::onInitialize` (creates the find-circle handle).
2. `ArkActor::onUpdate` (writes the beacon every frame).
3. `lib_comm_init` ("THIS MACHINE IS NOT AUTHORIZED").

The other uses that a battle passes through only pick lights, audio channel layout or lane flags,
and the normal play scene makes the same choices. One is a payment condition for the Japanese
licence key on style select, unrelated to battle.

Screen art isn't a barrier either. `find_arc_variant` tries `_v3` first, then `_v0`, whatever the
machine type. `scene_select_mode`, `scene_caution`, `dance_matching` and `scene_result` all ship a
`_v3` archive, so every cabinet loads the same battle art.

So all cabinet types need three local patches (retarget the `combined_mode` calls inside those three
functions) and no global change. `smx_hardware.force_gold_cabinet` stays a separate, lights-only
setting. Not checked on hardware: SD cabinets' 4:3 presentation of the battle screens.

## 5. Two instances on one computer

The loopback check is one of several blockers:

| Blocker | Where |
|---|---|
| Find-circle ignores packets from its own address | `fc_datagram` in `libavs-win64-ea3.dll` |
| Both instances bind UDP 5924 | find-circle |
| Both bind TCP 5700 on all interfaces. The second bind fails and the search aborts | `tcpcomm_init` -> `comm_socket_prepare` |
| Both bind UDP 6198, then 5700 | `udp_comm_init` |

With the import-slot layer of section 3, online mode opens none of these ports and never uses
find-circle, so all four go away together. Patching only the self-address check would not be enough.

Outside the game's network code, two instances also need their own game folder (shared
`mod-config.json`, `testmode-v.xml`, caches and log), PCBID, SpiceAPI port and test card.

## 6. The role decides early

`wait_local_matching_search` reads the side about a second after the matching screen opens.

- LEFT hosts and waits. RIGHT connects.
- On errors, and after the host's 10 s idle cycle, the search restarts and **re-reads the side**. A
  cabinet can therefore change role while waiting by changing its side byte, which allows re-pairing.
- Emptying the partner list ends the search natively ("no partner"), which is a clean way to cancel.

## 7. Existing mods that would break a battle

| Mod | Problem |
|---|---|
| `timer-freeze` | The matching screen's 60 s countdown never ends and the screen has no cancel button. On song pick, the partner gives up while a frozen cabinet idles |
| `premium-free` | `createNextSequence` raises the stage counter in one shared case for normal and battle stages. A frozen counter would repeat stage 1 |
| `autoplay`, `multiplayer-bot`, training, song speed, quick restart/fail | They alter outcomes or flow. See `mod-audit.md`. (An earlier note here said autoplay's score taint might miss battle play. It doesn't: the taint is set from the option, not the scene.) |
| `s-marvelous`, `power-user-statistics`, `ddr-selection` and other visual mods | They key on canonical scene 28, so they will be partly or fully inactive in battle |
| StepMania packs, custom `musicdb.xml` | The game looks up the partner's song without a null check. A song one side lacks probably crashes it |

## 8. bemani-buddy

- Server: axum 0.8 with one POST pipeline (`crates/game-server/src/server.rs`). The `ws` feature isn't
  enabled. Nothing else listens.
- Unknown PCBIDs are auto-registered (`auto_create_machine`). A PCBID is the only cabinet identity
  and isn't a secret.
- `EVENTS` lacks 97 (the battle switch). `handle_mergeddata_load` returns `result 0` but uses only
  the first player.
- `game-server-ffi` embeds the same server in the iOS app, so new routes appear there too.
- Its `AGENTS.md` requires a plan for non-trivial work, one step at a time with approval between steps.

## 9. Modpack

- The DLL has no network client today. `updater/` already ships rustls through `ureq`, including the
  Windows 7 build.
- The effective server URL is in the ea3 config property (`/ea3/network/services`) when `ea3_boot`
  runs. `ident_override` already has that property in hand, and spice2x writes its `-url` override
  there first.
- Reusable: `toast`, mod-menu rows, `scene_manager`, `stage_records::event_mode()`, checked patches.

## 10. Not yet known

- Real start-sync accuracy over the internet.
- Resolved: wire structs across builds (`wire-compatibility.md`) and mods in battle scenes (`mod-audit.md`).

## 11. Visual mods in battle (added 2026-12-23)

About 50 source files refer to the normal gameplay, song select or results scenes. The battle
versions are different canonical scenes (47/49 song select, 52 play, 54 results, 56 total results),
and battle play is a different class (`MatchingDancePlaySequence`), so
`song_reset::live_dps()` doesn't find it. `touch_controls/gates.rs` already handles both numberings
and is a precedent for a shared helper. Per-mod results belong in a separate audit file.

## 12. Found while designing (2026-12-23)

- The doc says the TCP link is rebuilt on **every** results screen. `ResultSequence::onUpdate` does it
  only when the network manager's result is "quit" or "failed", so a healthy match keeps one connection.
- The three cabinet-gate functions contain exactly 3, 3 and 1 calls to `combined_mode` on all eight
  builds.
- All 14 socket slots and 10 find-circle slots are used only through `call [rip+disp32]`, by the
  network code and `ArkActor`, on all eight builds.
- `touch_controls` treats a tap on the matching screen (45) as START, which clashes with START to
  cancel.
- The source-list detour is private to `folder_expansion` and must become a shared service.
- `docs/in_shop_battle_system.md` needs these corrections, plus those in section 2. Do that as part of
  the implementation.
