# Online Battle — Implementation Plan

Status: Approved 2026-12-23 (the maintainer approved the design and authorised autonomous work on the
plan and implementation overnight; he has not reviewed this file yet)

Design: `design/detailed-design.md`. `R` ids and section numbers refer to it. Live results go in
`progress.md`. The maintainer commits; agents never do.

Each step names its repository: **[BB]** bemani-buddy, **[MP]** modpack.

**Ready gates.** [BB] `cargo build`, `cargo test`, `cargo clippy --workspace --all-targets`, `cargo fmt`.
[MP] `cargo check --target x86_64-pc-windows-msvc`, `cargo fmt`, `./build.sh`, the step's
`validate_*.sh`, and the signature sweep when signatures changed.

**Test isolation.** Live tests use cloned game folders and a separate SQLite server, never the
maintainer's install or database.

## Checklist

- [x] Step 1: [MP] Fast navigation scripts and a second local instance
- [x] Step 2: [BB] `battle-protocol` crate and shared fixtures
- [x] Step 3: [BB] Lobby and limits
- [x] Step 4: [BB] WebSocket route, relay and configuration
- [x] Step 5: [BB] `battle-sim`, the fake cabinet, and end-to-end tests
- [x] Step 6: [BB] Event 97/98 and `mergeddata_load`
- [x] Step 7: [MP] Pure core: codec, virtual sockets, virtual partner, client state
- [x] Step 8: [MP] First online battle: import slots, cabinet gate, link, mod
- [x] Step 9: [MP] Battle session: suspended mods, timers, saved options
- [x] Step 10: [MP] Search experience: rooms, digit row, status text, cancel, notices
- [x] Step 11: [MP] Song filter and unknown-song backstop
- [x] Step 12: Two instances and bad-network runs
- [x] Step 13: [MP] Visual mods keyed on the play scene
- [x] Step 14: [MP] Song-select mods
- [x] Step 15: [MP] Background dancers
- [x] Step 16: [MP] DDR SELECTION
- [x] Step 17: Documentation and release integration

## Step 1: [MP] Fast navigation scripts and a second local instance

**Objective.** Drive one or two local games quickly and independently.

**Guidance.** Profile `scripts/game_nav/`. Replace fixed sleeps with waits on observed state. Give every
script an instance selection (game folder, PCBID, SpiceAPI port, log). Add an instance-setup script
(R29) and scripts to reach mode select and start a battle.

**Tests.** Timed runs of each script; two instances driven at once.

**Integration.** Used by every live step.

**Demo.** Two games at the title screen, each taken to mode select by one command.

## Step 2: [BB] `battle-protocol` crate and shared fixtures

**Objective.** One definition of the wire format (4.2, 5.4).

**Guidance.** Serde control messages, relay frame codec, and the game's packet codec with CRC. A fixture
file of messages, frames and packets that the modpack will copy.

**Tests.** Round trips, malformed input, fixtures, CRC against a known packet.

**Integration.** Used by steps 3-5.

**Demo.** `cargo test -p battle-protocol`.

## Step 3: [BB] Lobby and limits

**Objective.** Pairing rules and rate limits as pure code (4.3, 4.4, 5.3).

**Guidance.** A synchronous state machine: inputs are events plus the current time, outputs are messages to
send. No sockets, no sleeping.

**Tests.** Every rule in 4.3 and 4.6; every limit at its boundary.

**Integration.** Driven by step 4.

**Demo.** A test that prints a full pairing conversation.

## Step 4: [BB] WebSocket route, relay and configuration

**Objective.** A running relay on the existing listener (4.1, 4.4, 5.2).

**Guidance.** axum `ws`. PCBID check against the store. `[ddr_world.battle]`. Bounded queues.

**Tests.** In-process server on port 0: access rules, relay in both directions, drop and resume.

**Integration.** Hosts step 3.

**Demo.** Two test clients exchange frames through the real server.

## Step 5: [BB] `battle-sim`, the fake cabinet, and end-to-end tests

**Objective.** A scripted opponent (4.7, R28).

**Guidance.** A pure model of LibComm's host and guest steps, plus a thin network shell. Network
conditions are applied in the shell.

**Tests.** Two simulated cabinets complete a match in each style; drop and resume in each phase.

**Integration.** Uses steps 2-4. Used by every later live step.

**Demo.** Two terminals playing each other through the server.

## Step 6: [BB] Event 97/98 and `mergeddata_load`

**Objective.** The server's side of enabling and starting a battle (4.5, R20, R21).

**Tests.** Events by configuration; `mergeddata_load` with mixed, unknown and guest players.

**Integration.** The game shows BATTLE only with this.

**Demo.** The response contains 97, or 98 when disabled.

## Step 7: [MP] Pure core

**Objective.** Everything that doesn't touch the game (4.10, 4.11, 4.14, 5.1), under
`scripts/validate_online_battle.sh`.

**Guidance.** `services/battle_net/{protocol,packet,vsocket,vpeer,client}.rs`, free of `crate::`.

**Tests.** As listed in section 7 of the design, plus the shared fixtures.

**Integration.** Step 8 wires it to the game.

**Demo.** The harness passes, including two client models playing through an in-memory relay.

## Step 8: [MP] First online battle

**Objective.** A real game completes a battle against `battle-sim`. This is the step most likely to
invalidate the design, so it comes before any polish.

**Guidance.** `core/import_table`, the seven gate calls, the replacement functions, the link thread, the role
hold, and the `online-battle` mod with its configuration (4.9-4.14). Everything applies in the
`ea3_boot` callback, all or nothing.

**Tests.** Signature sweep and import-slot check on every build. Live: battle as host and as guest;
LAN mode and mod-off leave the game stock.

**Integration.** Joins steps 1-7.

**Demo.** Two songs and total results against the fake cabinet, on a non-gold cabinet type.

## Step 9: [MP] Battle session

**Objective.** `services/battle_session` (4.15): suspended mods, normal timers, saved options (R13, R14,
R16, R17).

**Tests.** Pure begin/end logic. Live: song 2 follows song 1 with premium free on; timers count down with
timer freeze on; both are back afterwards; saved options are present in battle.

**Integration.** Used by steps 10-16.

**Demo.** A full battle with every mod enabled.

## Step 10: [MP] Search experience

**Objective.** R4-R8: rooms, the digit row, status text, START to cancel, waiting notices, and the touch
change (4.18, 4.19).

**Tests.** Digit entry, notice and cancel rules in the harness. Live: matching rooms pair, different
rooms don't, cancel returns to a normal game.

**Demo.** A room code typed on the pinpad and used at once.

## Step 11: [MP] Song filter and unknown-song backstop

**Objective.** R9 and 4.17.

**Guidance.** Promote the source-list detour to `services/song_list_filter`; `folder-expansion` becomes its
first subscriber with unchanged behaviour.

**Tests.** Filter composition and packet inspection in the harness. Live: a song missing from the fake
cabinet's list isn't offered; a forced unknown pick falls back to normal play.

**Demo.** A short common list on the wheel.

## Step 12: Two instances and bad-network runs

**Objective.** R11, and the start-time question.

**Guidance.** Two games on one computer in each style. Then the fake cabinet with delay, jitter, loss and
drops in each phase. Record start-time differences.

**Tests.** The live matrix in `progress.md`.

**Demo.** Two windows finishing a battle against each other.

## Step 13: [MP] Visual mods keyed on the play scene

**Objective.** S-Marvelous, stats widgets, playfield and overlay styling, perspective, per-song offsets and
the audio clock work in battle (R15, 4.16).

**Guidance.** Shared scene tests in `types/scenes.rs`. Suspended mods keep their own tests.

**Tests.** Scene-test unit tests; each mod's harness. Live: screenshots of each in battle.

**Demo.** A battle with all of them on.

## Step 14: [MP] Song-select mods

**Objective.** Song length, lamp badges, offsets UI, wheel cards, series filter, classic difficulty and WebUI
options at battle song select.

**Tests.** Live check in canonical scenes 47 and 49.

**Demo.** Battle song select looks like the normal one.

## Step 15: [MP] Background dancers

**Objective.** Dancers and stages in battle play.

**Guidance.** Extend the play-scene lookup with the battle class, derived offsets and normalised steps. Restart
and seek refuse the battle kind.

**Tests.** Step mapping in the harness; sweep for the new derivations. Live: both songs.

**Demo.** Dancers behind the battle HUD.

## Step 16: [MP] DDR SELECTION

**Objective.** Era HUDs in battle, with the World HUD as the fallback for any era that conflicts.

**Tests.** Live screenshot of each era with the battle HUD.

**Demo.** A battle in at least one era.

## Step 17: Documentation and release integration

**Objective.** Both READMEs, the corrected battle doc, module docs, configuration samples, and a final
full pass of every gate.

**Tests.** All gates in both repositories.

**Demo.** A reader can set up an online battle from the README alone.
