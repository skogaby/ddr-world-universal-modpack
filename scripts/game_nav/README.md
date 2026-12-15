# game_nav — scripted navigation for DDR World under CrossOver/Wine

Shell scripts that drive a locally running DanceDanceRevolution World cabinet
(spice2x under CrossOver/Wine) via the SpiceAPI, for automated testing of the
hook DLL. They launch the game, log a player in, pay a session with GALAXY
PLAY (PASELI), reach song select / options / gameplay, and soft-restart or
shut the game down — screenshotting along the way for verification.
`click.sh` / `drag.sh` / `scroll.sh` / `hold.sh` / `rclick.sh` / `tap2.sh` feed synthetic
touch and mouse input to the hook through a command file (no real mouse
events, no focus change).

All scripts: bash, `set -e`, source `lib.sh`, accept
`[--host HOST] [--port PORT] [--password PASS]` before positional args, and
carry a comment header documenting precondition → postcondition. Defaults:
`localhost`, port `1337`, no password.

The SpiceAPI password is whatever the running game was started with.
`launch.sh` passes `-apipass` only when given `--password`, so a game it
started without one needs no flag on any script (a wrong `--password` then
fails with "connection closed"). A game started some other way with
`-apipass PASS` (e.g. your own `gamestart.bat`) needs `--password PASS` on
every script.

```bash
# Typical session (game launched by launch.sh, no API password)
./scripts/game_nav/launch.sh
./scripts/game_nav/to_song_select.sh  E0040159F4D19F72 1337
./scripts/game_nav/open_options.sh
./scripts/game_nav/open_options.sh                     # toggle closed
./scripts/game_nav/start_song.sh
./scripts/game_nav/restart_inplace.sh                  # fast reset to title
./scripts/game_nav/click.sh           640 360          # synthetic tap at canvas (640,360)
./scripts/game_nav/shutdown.sh

# With an API password (also passed to the game by launch.sh)
./scripts/game_nav/launch.sh          --host 127.0.0.1 --port 1337 --password lolhax
./scripts/game_nav/screenshot.sh      --password lolhax
```

## Standard test credentials

| | |
|---|---|
| Card ID | `E0040159F4D19F72` |
| PIN | `1337` |

This card has an EXISTING profile (dancer `AAAAAAAA`) with a PASELI balance.
**Always use this card.** A different/new card diverts into the first-time
registration flow (name entry, etc.), which desyncs every scripted sequence
and has no PASELI to pay with.

## State map

```
boot (black) ──~2-4 min──> title/attract loop
                             │  (title screen <-> DEMONSTRATION songs, ~60-70s cycle;
                             │   card reader live throughout)
                             │ card insert
                             ▼
                    SELECT LANGUAGE (ENGLISH pre-highlighted; brief)
                             │ P1 Start
                             ▼
                    Confirm e-amusement pass — PIN entry
                             │ keypad PIN (auto-submits at 4 digits)
                             ▼
                    PLAYER1 PROFILE splash (name/stars/rank/league)
                             │ P1 Start x4 (profile -> SELECT MODE, solo)
                             ▼
                    PLAYER1 Payment  ── cursor starts on [Back]
                             │ Menu Down x3:
                             │   Back -> PREMIUM PLAY with PASELI (130)
                             │        -> NORMAL PLAY with PASELI (100)
                             │        -> GALAXY PLAY with PASELI (360)   <- select this
                             │ (4th row: NORMAL PLAY with CREDITS — coin path, OBSOLETE)
                             │ P1 Start (confirm) + P1 Start (skip CAUTION splash)
                             ▼
                    SELECT MUSIC (song select; bottom bar shows PASELI: ******)
                       │ keypad 9              │ P1 Start x2
                       ▼                       ▼
                 P1 Option overlay      difficulty confirm -> GAME PLAY
```

Payment is **GALAXY PLAY with PASELI**. The coin/credits flow that earlier
revisions of `to_song_select.sh` used (coin insert + "NORMAL PLAY with
CREDITS") is obsolete and has been removed.

## Scripts

### `lib.sh`
Shared helpers — source it, don't run it. `parse_common_flags`, `cli`,
`press <button> [hold]`, `screenshot <path>`, `avg_color`, `strip_color`,
`is_title_screen`, `game_running`, `wait_for_api`, `wait_for_title`,
`touch_cmd`, `canvas_args` (see `click.sh`). Also
holds `DDR_DIR` (game install) and `WINE_BIN` (CrossOver wine).

### `launch.sh`
- **Pre:** none (idempotent; one instance max). **Post:** SpiceAPI up, game at title/attract.
- If the game is already running it reports the current state and exits 0.
- Cold start runs wine with the full spice64 argument set. **`-icmphook` is
  vital**: it fakes the AVS ICMP keepalive that Wine cannot create (raw ICMP
  socket). Without it the game boots but network sticks at CHECKING and
  PASELI is NOT AVAILABLE — login/payment impossible.
- Boot to title takes ~2–4 minutes; the script polls (`wait_for_api` +
  `wait_for_title`), no manual waiting needed.

### `screenshot.sh [OUTPUT_PATH]`
- **Pre:** game running. **Post:** JPEG at OUTPUT_PATH (default timestamped in /tmp), path echoed.

### `login.sh <CARD_ID> <PIN>`
- **Pre:** title/attract (demo frames fine), nobody carded in, eamuse ONLINE,
  existing card profile. **Post:** P1 logged in, GALAXY PLAY (PASELI) paid,
  at SELECT MUSIC.
- The canonical, deterministic card-in sequence (fixed sleeps, no frame
  analysis): card insert → Start (language) → PIN → Start ×4 (profile/mode)
  → Menu Down ×3 + Start ×2 (GALAXY PLAY payment + CAUTION skip).
- **Do not add screens/steps here without re-validating on the cabinet** —
  every downstream flow builds on this exact sequence.

### `to_song_select.sh <CARD_ID> <PIN>`
- Thin wrapper: runs `login.sh` with the same args, waits for the
  CAUTION→logo→SELECT MUSIC transition to settle, saves a reference
  screenshot. Same pre/post as `login.sh`.

### `open_options.sh [PLAYER]`
- **Pre:** at SELECT MUSIC (or difficulty confirm). **Post:** "P1 Option"
  overlay open on the Basic tab (SCROLL SPEED / DANCE GAUGE / ARROW
  PLACEMENT; more tabs incl. MODS via Menu Left/Right).
- Keypad key 9 = OPTION (see the on-screen numpad legend). It **toggles** —
  run again to close. PLAYER 0 = P1 keypad (default), 1 = P2.

### `start_song.sh`
- **Pre:** at SELECT MUSIC, a song highlighted, options overlay CLOSED.
  **Post:** in GAME PLAY (selected song, last-used difficulty).
- Start ×2 (song → difficulty confirm), then waits out the intro splash.

### `restart_inplace.sh`
- **Pre:** game running (any state, even mid-gameplay; in-progress session is
  lost). **Post:** soft-rebooted, back at title/attract (~80–120s).
- Much faster than shutdown + launch — prefer it between test iterations.
- Mechanism: `Test` button → operator menu (cursor on I/O CHECK) →
  `P1 Menu Up` (wraps to last item, GAME MODE) → `P1 Start`.

### `shutdown.sh`
- **Pre:** none (no-op if not running). **Post:** spice64/wine stopped,
  SpiceAPI dead. Tries `control exit` first, falls back to `pkill -f spice64`.

### `click.sh`, `hold.sh`, `drag.sh`, `scroll.sh`, `rclick.sh`, `tap2.sh` (synthetic touch / mouse input)
- **Pre:** game running with the hook's debug synthetic contact source on:
  `"debug_input_file": true` in the `touch_controls` section of
  `mod-config.json` (operator-only key, never written by the DLL), or
  `DDR_TOUCH_DEBUG_INPUT=1` in the game's environment. **Post:** one command
  queued in `<install>/touch_debug_input.txt`; the hook reads it within
  ~100 ms.
- **No real mouse events and no window focus change** — the Mac stays usable
  while tests run (maintainer constraint 2026-12-14). Verify outcomes with
  `screenshot.sh` and the hook log.
- All coordinates are on the game's 1280×720 logical canvas:

  | Script | Command written |
  |---|---|
  | `click.sh X Y [--hold MS] [--touch]` | `tap X Y` (`hold X Y MS` with `--hold`) |
  | `hold.sh X Y [MS] [--touch]` | `hold X Y MS` (default 700 — a long press) |
  | `drag.sh X1 Y1 X2 Y2 [MS] [--touch]` | `drag …` (default 300 ms; short = a flick; X2 / Y2 may be off the canvas) |
  | `scroll.sh X Y NOTCHES [--delta D] [--horizontal]` | `wheel X Y NOTCHES [D]` (positive = up; `D` < 120 = sub-notch deltas); `--horizontal` → `hwheel` (positive = right) |
  | `rclick.sh X Y` | `rclick X Y` |
  | `tap2.sh X1 Y1 X2 Y2 [--hold MS] [--stagger MS]` | `touch2 X1 Y1 X2 Y2 [MS [STAGGER]]` — two concurrent Touch contacts (a two-finger tap = back where requested; defaults hold 100, stagger 30) |

  `--touch` makes the source Touch (touch lift grace and slop) instead of
  Mouse. The full command set (also `down` / `move` / `up` / `wait`, and
  `touch:N down|move|up X Y` for labelled concurrent contacts) is
  documented in `src/services/touch_input/debug_script.rs`; `lib.sh`'s
  `touch_cmd "<command>"` writes any of them. Mouse commands also move the
  hook's software cursor (`move X Y` with no button down = a hover); a
  `touch …` command hides it, like real input.
- Events go through the hook's normal pipeline from the client-pixel stage
  on (canvas mapping, lift grace, gestures, consumers); only the window-message
  policy (foreground / activation rule) is skipped. Commands run in order,
  100 ms apart. The file is created atomically (temp file + hard link); while
  an unread one exists the script waits up to 3 s, then fails.

## Button inventory (`spice2x-cli buttons read`)

```
Service   Test   Coin Mech
P1 Start  P1 Panel Up  P1 Panel Down  P1 Panel Left  P1 Panel Right
          P1 Menu Up   P1 Menu Down   P1 Menu Left   P1 Menu Right
P2 Start  P2 Panel Up  P2 Panel Down  P2 Panel Left  P2 Panel Right
          P2 Menu Up   P2 Menu Down   P2 Menu Left   P2 Menu Right
```

Panel = dance pad arrows (gameplay); Menu = cabinet menu buttons (UI
navigation). Keypads are separate: `cli keypads write <0|1> "<digits>"`
(PIN entry, numpad shortcuts like 9=OPTION at song select).

## Timing quirks

- **Attract cycle:** title screen and DEMONSTRATION gameplay alternate
  (~60–70s per cycle). `is_title_screen` only matches the green title frame,
  so a "not at title" report may just mean mid-demo — `wait_for_title` rides
  the cycle out. Card insert works during demos too.
- **Eco mode:** after idling, the title dims to a near-black frame with only
  the green "Scan your e-amusement pass" strip. `is_title_screen` has a
  special case for it (dark frame + green strip at y≈620–665).
- **Boot:** pure black for a long time; SpiceAPI comes up well before the
  title (~2–4 min total). Green transition splashes (CAUTION, logo) look
  like the title to naive average-color checks — beware in new checks.
- **Post-boot network:** the bottom bar goes CHECKING → ONLINE within ~a
  minute of reaching the title. Don't card in while CHECKING.

## Troubleshooting

- **Network stuck at CHECKING / "PASELI cannot be used":** the launch was
  missing `-icmphook` (see `launch.sh`), or the bemani-buddy eamuse server
  (127.0.0.1:5720) is down. Relaunch with the flag; don't touch the server.
- **Hung/crashed:** `pkill -f spice64`, then `launch.sh`.
- **Game log:** `<install>/log.txt` (install dir in `lib.sh`; path has spaces
  — quote it). Wine/launcher output: `/tmp/ddr_run.log`.
- **Sequence desynced mid-flow** (wrong screen for the next press):
  `restart_inplace.sh` and start over from title.
- **SpiceAPI dead but process alive:** the API notification toasts in-game
  show connect/disconnect spam; if `cli info launcher` fails repeatedly,
  treat as hung.
