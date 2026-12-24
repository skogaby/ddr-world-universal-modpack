# Idea honing — Online battle

Decision register. `Status`: Proposed / Accepted / Overridden / Assumed / Open.
Readiness Confirmed 2026-12-23

★ = probably not considered yet. Evidence: `research/orientation.md`.

| ID | Decision | Why it matters | Recommendation | Status |
|---|---|---|---|---|
| D1 | v1 scope | Bounds everything | Two cabinets, stock two-song battle, Single / Double / DUO, using the game's own screens. No new game screens, no web UI | Accepted |
| D2 | Server link | Public interface of both repos | One outbound WebSocket per cabinet to bemani-buddy, carrying presence, matchmaking and relay. Replaces the doc's separate HTTP queue + relay link | Accepted |
| D3 ★ | Where the modpack intercepts | Replaces the doc's hook list | Swap `gamemdx.dll`'s import slots for sockets and find-circle with a virtual network. LibComm runs unmodified | Accepted |
| D4 | Matchmaking and room codes | User-visible | First come, first served within a style, public by default. Optional 4-digit room code typed on the pinpad from a mod-menu row, saved to `mod-config.json`. Both cabinets use the same number; blank = public | Accepted |
| D5 | Who can be paired | Crash safety | Same game datecode, same style, same room, same protocol version | Accepted |
| D6 ★ | Songs one side lacks | Probable crash | Exchange song lists when paired and show only songs both cabinets have during the battle pick. Refuse the match if the lists can't be exchanged | Accepted |
| D7 | All cabinet types | Requested | Patch only the three battle gates. No global cabinet-type change, no dependency on `force_gold_cabinet`. Applies to stock LAN battle too | Accepted |
| D8 | Two instances on one computer | Requested | Supported in online mode, where no battle ports are opened. Not supported for stock LAN battle | Accepted |
| D9 ★ | Mods during battle | Fairness, broken flow | Suspend outcome- and flow-changing mods for the whole battle: autoplay, bot, training, song speed, quick restart/fail, premium free. Restore them afterwards | Accepted |
| D10 ★ | Timers during battle | `timer-freeze` would hang the search | Timers run normally in battle scenes even with `timer-freeze` on | Accepted |
| D11 ★ | Waiting for an opponent | The screen has no way out today | 60 s search, START cancels into a normal game. Other online cabinets get a "player waiting" notice at the title and mode select | Accepted |
| D12 | Access control | Security; new public route | Accept known, enabled PCBIDs only, as e-amusement does. Random per-match session ids made by the server. Size, rate and connection limits. PCBIDs never reach the opponent | Accepted |
| D13 | Mod identity and default | Config, user-visible | New mod `online-battle`, default OFF for the first release. Mode row: ONLINE / LAN | Accepted |
| D14 | Which server | Config | The cabinet's own e-amusement server, detected automatically. Operator-only override for a different one | Accepted |
| D15 | Encryption | DLL size; privacy | `wss` when the server URL is `https`, plain `ws` otherwise | Accepted |
| D16 | Battle switch | Server behaviour for all clients | bemani-buddy sends event 97 by default, with a config switch to turn battle off | Accepted |
| D17 | Mixed-league players | Song availability | The session uses the highest league class of the players present | Accepted |
| D18 | Server storage | Two database dialects | None in v1: matches live in memory. Match history and `battle_mode` tagging later | Accepted |
| D19 | Visual mods in battle | User-visible; largest modpack work item | They must work in battle (maintainer, 2026-12-23), across the battle song select, play and results scenes. See details for the groups and order | Overridden |
| D20 | Connection drops | Failure behaviour | Use the game's own failure paths. The server holds a match for 120 s after a drop (was 15 s): the game reconnects on the results screen, so the hold must outlast the rest of a song | Assumed |
| D21 | Score traffic | Bandwidth, lag build-up | Send only the newest score, at most 30 times a second. Start sync stays at full rate | Assumed |
| D22 | Addresses | Privacy; section 2 of orientation | Cabinets see made-up addresses, never each other's real ones | Assumed |
| D23 | Nearby LAN cabinets | Mixing | Ignored while the mode is ONLINE | Assumed |
| D24 | Build coverage | Repo rule | All supported builds. If anything needed is missing, the mod stays off with one warning | Assumed |
| D25 | Test tools | Testing without two games | A headless fake cabinet in bemani-buddy that queues, plays a scripted opponent and simulates delay and drops. A script to launch a second local instance | Assumed |
| D26 | Planning records | Two repos | One design and plan here, each step labelled with its repo. bemani-buddy gets a short pointer to it, and its stop-after-each-step rule applies to its steps | Assumed |
| D29 | Autoplay in battle for local testing | Maintainer request, 2026-12-23; exception to D9 | Autoplay is allowed in battle when the existing watermark-suppression environment variable is set. Score saves stay blocked, as today | Accepted |
| D30 | Limit on D29 | The variable would otherwise allow autoplay against strangers | While it is set, the cabinet matches only by room code, never in the public queue | Accepted |
| D28 | Saved mod options in battle | Found by the audit: they load only at normal song select, so a player going straight to battle would lose all of them | Also load them at battle song select | Assumed |
| D27 | Judgement and audio helpers in battle | Follows from D9 + D19 | Per-song judgement offsets and the audio clock fix work in battle (calibration, no advantage). Assist tick is suspended, because it already blocks score saving today | Accepted |

## Details

### D2 — Server link
A persistent link gives an answer within one round trip, inside the roughly one-second window before
the game reads its side. It also makes presence notices (D11) possible.
Rejected: HTTP queue + separate relay socket (two lifecycles, a slower answer, polling for presence).

### D3 — Interception
Rejected: hooking eleven LibComm functions as in the doc. An inlined liveness check bypasses one of
them, and it needs eleven signatures per build.
One small detour is still likely: holding the search until the role is known, if the server is slow.

### D5 — Pairing key
Same datecode matches the stock rule. Cross-version pairing could enlarge the pool later, once the
wire structs are compared across builds.

### D8 — Two instances
Stock LAN battle on one computer would need different ports per instance as well as the find-circle
change, and would test code that online play doesn't use.

### D12 — Access control
A PCBID is not a secret, so this is the same level of trust as the e-amusement service itself.
Anyone who can reach the server and knows a registered PCBID can join the queue. They can send
messages only to the opponent they're paired with. Auto-registration means "known" is weak unless the
operator disables machines; stronger authentication would be a server-wide project.

### D13 — Mode row
LAN = the stock transport, with the cabinet gates still opened (D7).

### D4 — Room codes
- A mod-menu row, ROOM CODE, opens a small entry mode: type four digits on the pinpad. Outside that
  mode the menu keeps its current pinpad keys (0-0-0 closes, 1/3 switch tabs).
- The value is stored in the mod's own `mod-config.json` section, so it can also be edited by hand. It
  takes effect at the next search, with no restart, and stays until cleared.
- A room isn't created or registered. The server pairs only cabinets whose code is equal; blank is
  the public queue.
- The search screen shows PUBLIC or the room number, so a forgotten code is visible.
- "Player waiting" notices go only to cabinets with the same code.
- Four digits avoid accidental pairing. They're not a password.
Rejected: a plain left/right number row (too slow for 4 digits), and config file only (needs a
keyboard and a restart at the cabinet).

### D19 — Visual mods (overridden 2026-12-23)
Maintainer: "Visual mods should still function during battle mode."
From a first pass over `src/`, three groups:
1. **Keyed on the scene number** (normal play is canonical 28, battle play is 52): `s_marvelous`,
   `power_user_statistics`, `playfield_styling`, `player_perspective`, `overlay_element_styling`.
   Mostly a shared "is this gameplay / results / song select" test in place of the constant.
2. **Keyed on the normal play scene's class** (`song_reset::live_dps`): `background_dancers`,
   `ddr_selection`. Battle play is a different class with different child offsets, so these need
   real work. `ddr_selection` also refuses battle on purpose today.
3. **Song-select mods** (battle song select is canonical 47/49): `music_wheel_song_length`,
   `webui_options`, lamp badges, `note_types_expansion` and others. To be audited.
All are in v1 scope. Group 2 comes last in the plan. S-Marvelous counts stay local: the game's
messages have no field for them, so an opponent's aren't shown.

Follow-up (2026-12-23): the visual mods already work alongside `two_player_bpl_mode`. That mod adds the
battle HUD to the **normal** play scene (canonical 28, `DancePlaySequence`), so nothing changes for
mods that key on it. Online battle runs the game's real battle scene (canonical 52,
`MatchingDancePlaySequence`), so the detection work above is still needed. What it does show: the
visual mods and the battle HUD can share the screen, and mods that hook the per-player actor
(`GamePlayActor`, the same class in both scenes) have a good chance of working unchanged.
`two_player_bpl_mode` itself stays inactive in a real battle, so there is no double HUD.
Rejected: running online battles inside the normal play scene to reuse that mod. We would have to
rebuild the start sync, score exchange and results handling that the real battle scene does itself.

### D25 — The fake cabinet
A separate developer tool in the `bemani-buddy` workspace, like `packet-logger`. It isn't part of the
running server and players can't summon it.
- Connects to the server's battle route as a cabinet would, with its own PCBID, style and room code,
  so it exercises the real queue and relay.
- Speaks the game's own battle packets and can be host or guest, whichever the server assigns.
- Has no charts. It accepts the real cabinet's song list as its own, picks a given or random song from
  it, and produces scores by a rule: follow the opponent with an offset, or climb to a set total.
- Doesn't need the song length. As host it answers when the game reports its result. As guest it may
  report early, because the game stores the result until its own song ends.
- Can add delay, jitter, stalls and disconnects at a chosen point.
- Logs each step and an estimate of how far apart the two sides started.
- Two of them can play each other without a game, which gives the server an automated test.
It can't check rendering, audio or the second cabinet's screens. That needs two real instances.
