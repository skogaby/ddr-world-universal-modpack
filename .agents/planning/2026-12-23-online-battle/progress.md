# Online Battle — Progress

Updated: 2026-12-23
Status: Step 17 of 17 — done; the maintainer's own test and the open checks below remain

**NEXT ACTION:** the maintainer tests on his install and server; then the open checks below.

Resume: read `design/detailed-design.md`, then `implementation/plan.md` (checklist). Nothing is
committed in either repository; the maintainer commits.

## Done

- 1 [MP] `scripts/game_nav/` rewritten around `nav.py`: headless, per-instance, 2–10 times faster.
- 2–6 [BB] protocol crate, lobby, WebSocket route, `battle-sim`, event 97/98, `mergeddata_load`.
- 7 [MP] pure core in `src/services/battle_net/` (`scripts/validate_online_battle.sh`).
- 8 [MP] `core/battle_sites.rs` (all 8 builds), `battle_net/engine.rs` + `link.rs`, `mods/online_battle/`.

## Deploy & test log

- 02:38 instance a vs. `battle-sim`, single, a as guest: matched, both songs played, results, total
  results, save. Start difference about 32 ms as the simulator measures it. Timers ran and the stage
  advanced with Timer Freeze and Premium Free on; both came back afterwards.

- 02:47 a vs. b (two real games): matched, both songs, results, total results.
- 02:58 3D stages (background-dancers) in battle on both.
- 03:03 autoplay from the saved profile; live scores both ways; DDR SELECTION 1stMIX vs. SuperNOVA;
  saves suppressed. 03:08 double style with the DDR A and A3 themes. 03:11 DUO, four players.
- 03:13 START cancels a search: "Unable to match", then normal song select; timers frozen again.
- 03:14 opponent with 100 songs: 1527 of 1627 chart entries hidden. With nothing left on the wheel the
  game sends its default pick; the backstop closes the connection and the game goes on normally.
- 03:17 opponent's link lost for 6 s in a song: the game never reconnected (see below).
- 03:29 the same for 8 s with streams that outlive the link: unnoticed, results exchanged.

- 03:32 the opponent quits for good in song 2: given up after 45 s, results without a rank, normal end.
- 03:35 menu rows: TRANSPORT, ROOM CODE typed, replaced and cleared. 03:36 LAN: real find-circle on
  UDP 5924. 03:37 mod off: stock mode select.
- 03:48 public queue without `DDR_DISABLE_AUTOPLAY_MARK`: matched, autoplay held back.
- 03:51 normal play after all this: folder exclusion, A3 stage panel, quick restart, autoplay.
- 03:53 the 20261124 build (clone c) against the simulator: song 1 and results.

## Not tested

- Real hardware: gold, SD (4:3) and other cabinets; how the battle screens look there.
- A LAN battle between two cabinets, and whether the test menu offers the matching group on
  non-gold cabinets.
- Two sites over the real internet; `wss`; a server behind a reverse proxy.
- The Windows 7 build (it compiles).
- Tapping on the matching screen with touch controls.
- A battle where the two song lists really differ by a few songs (tested with 100 of 1484).
- The other supported builds (sites resolve on all eight; only 20260915 and 20261124 were played).

## Deviations & open questions

- **Streams outlive a lost link** (design 4.6 said they break, trusting the game's reconnect on the
  results screen; live, it didn't reconnect). Stream frames are counted; `Resync` (frame kind 5) says how
  many arrived, and the rest is sent again. An opponent away for 45 s is given up.
- DDR SELECTION in battle: HUD only. World's own stage panel, READY! and banners stay.

- The gate has 8 classifier calls, not 7: `LibComm::Init` is split into chained unwind entries, and the
  call that decides is in the first piece.
- No scene hook starts the search. The game publishes its style in the search's second step; the search
  starts there, and the third step (choosing the side) is held until the server answers.
- `ring` needs the MSVC headers even for a type check, so it is `cargo xwin check` now, not `cargo check`.
- Rustls' post-quantum warning is silenced: the alternative provider doesn't run on Windows 7.

## Key facts for a cold resume

- Rig: `~/.cache/ddr-battle-rig/` — `server.sh`, `env`, `redeploy.sh a b`, `battle.sh a single`,
  `sim.sh`, `shot.sh`, `shots.sh`, `log.sh`, `finish.sh`, `mem.py`.
- `DDR_DISABLE_AUTOPLAY_MARK=1` is in the maintainer's shell, so the instances battle only in a room
  (`online_battle.room` = 1234).
- SpiceAPI ports: a 1341, b 1343.
