# game_nav — scripted navigation for DDR World under CrossOver/Wine

Scripts that drive locally running DanceDanceRevolution World cabinets
(spice2x under CrossOver/Wine) for unattended testing of the hook DLL: launch,
card in, pay, reach MODE SELECT / song select / gameplay, soft-restart, stop.
Several instances can run at once.

Each script is a thin wrapper around `nav.py` (python3, standard library only),
which keeps one SpiceAPI connection open and follows the game's `log.txt`: the
hook's scene-change lines, and the game's own `ENTRYFLOW` lines for the card-in.
It waits for states, not for fixed times. Nothing needs window focus or the
display. A state that isn't reached ends the script with `ERROR: …` on stderr
and exit code 1. `click.sh` and the other touch scripts use `lib.sh`.

```bash
export GAME_NAV_INSTANCE=a            # or --instance a on every command
cd scripts/game_nav
./deploy_dll.sh                       # release-built DLL -> the (stopped) instance
./set_config.sh mods.autoplay=true
./launch.sh                           # -> title
./to_mode_select.sh                   # -> MODE SELECT, card in
./press.sh "P1 Menu Right"
./to_song_select.sh                   # from the title or from MODE SELECT
./start_song.sh --playing
./wait_scene.sh RESULTS_DETAIL 180
./screenshot.sh /tmp/result.jpg
./restart_inplace.sh                  # -> title, same DLL
./shutdown.sh
```

## Instances

| | `main` (default) | `a` | `b` | `c` |
|---|---|---|---|---|
| Folder | `$DDR_WORLD_INSTALL` | `C:\ddr_battle_a\contents` | `C:\ddr_battle_b\contents` | `C:\ddr_battle_c\contents` |
| SpiceAPI port | 1337 | 1341 | 1343 | 1345 |
| PCBID | …AB849 | …AB84A | …AB84B | …AB84C |
| Server | 127.0.0.1:5720 | 127.0.0.1:5721 | 127.0.0.1:5721 | 127.0.0.1:5721 |
| Card (P1 / P2) | …9F72 / …9F73 | …9F72 / …9F74 | …9F73 / …9F75 | …9F74 / …9F75 |
| Wine output | `/tmp/ddr_run.log` | `/tmp/ddr_run_a.log` | `/tmp/ddr_run_b.log` | `/tmp/ddr_run_c.log` |

- **Ports must be at least two apart**: spice2x also listens on port + 1 (WebSocket).
- Full card ids are `E0040159F4D1` + the four digits, PIN `1337`; all have a profile
  and PASELI. A card without a profile would divert into registration; the scripts
  stop with an error there.
- The clones live in the same bottle as the main install. Their server is the test
  rig's: `~/.cache/ddr-battle-rig/server.sh start|stop|restart`.

**Common flags**, accepted anywhere on the command line of every script; each has an
environment variable: `--instance` (`GAME_NAV_INSTANCE`), `--port`, `--dir`, `--pcbid`,
`--url`, `--card`, `--card2`, `--pin`, `--password` (`GAME_NAV_PORT`, …), and `--host`.
`--password` is the SpiceAPI password: `launch.sh` passes it to the game (`-apipass`),
and the other scripts then need it too.

Scripts only ever signal processes whose command line is the full path of their own
instance's `spice64.exe`. Never use `pkill -f spice64` or `wineserver -k`: they take
every instance down.

## Scripts

| Script | From → to |
|---|---|
| `setup_instance.sh NAME [--port P --pcbid ID --card C --card2 C]` | Clones `$DDR_WORLD_INSTALL` copy-on-write (~20 s, no extra space); prints the settings. An existing clone is left alone. A name outside a/b/c needs the flags, once. |
| `deploy_dll.sh --instance X [--data-mods] [DLL]` | Copies the release DLL (`--data-mods`: also repo `data_mods` files that differ). Refuses while X runs. |
| `set_config.sh --instance X key.path=value …` | Edits `mod-config.json`; values are JSON, else text. `key.path` alone prints it. Refuses while X runs, unless `--force`. |
| `launch.sh [--timeout S] [--no-wait] [spice flags…]` | Nothing → title. Already running: says where it is. Extra flags go to spice64 (e.g. `-autofps`). |
| `to_mode_select.sh [--two] [CARD PIN]` | Title/attract → MODE SELECT, before choosing a mode or paying. `--two`: second card on reader 1; DUO MODE is then preselected. |
| `to_song_select.sh [--two] [--plan galaxy\|premium\|normal] [CARD PIN]` | Title, or MODE SELECT, → paid → SELECT MUSIC. `login.sh` is the older name. |
| `open_options.sh [0\|1]` | Toggles the options overlay at song select (keypad 9). One shared overlay with two players. |
| `start_song.sh [--two] [--playing]` | Song select → GAMEPLAY scene (intro splash still up), or with `--playing` until the song runs. |
| `restart_inplace.sh` | Any state → title, through the operator menu. Does not reload the DLL. |
| `press.sh BUTTON… [--hold S] [--times N] [--gap S]` | Presses buttons (several = together). `press.sh --keypad 0\|1 DIGITS` types. |
| `scene.sh` | Prints the current scene, `25 SONG_SELECT`. |
| `wait_scene.sh SCENE[,SCENE…] [S]` | Until one of them is current or is logged; default 60 s. Numbers or names. |
| `wait_log.sh REGEX [S] [--since-start]` | Until a new log line matches; prints it. |
| `screenshot.sh [PATH]` | JPEG of the current frame. |
| `shutdown.sh` / `kill_instance.sh --instance X` | Stops one instance (SIGTERM, then SIGKILL / SIGKILL at once). |

`kill_instance.sh`, `deploy_dll.sh` and `set_config.sh` insist on an explicit instance.

`wait_scene.sh` and `wait_log.sh` see what is logged after they start. For something a
press triggers at once, start the wait first (`./wait_log.sh … & ./press.sh …; wait`)
or use `--since-start`.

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

## State map

```
boot ──> title / attract loop (14 <-> 16; card reader live throughout)
           │ card on reader 0
         LANGUAGE_SELECT (42) ── Start ──> EAM_ENTRY (19): PIN, profile
           │   ALREADYEAPASS_INPUTPASSWORD  -> type the PIN
           │   CREDIT_EACOIN_CHECKIN_SUCCESS -> profile shown, Start
           │   CREDIT_EACOIN_SELECTMODE     -> alone: hold Start 1 s; two players: Start
         MODE_SELECT (20) ── Start ──> payment window, cursor on [Back]
           │   Menu Down x1 PREMIUM, x2 NORMAL, x3 GALAXY; Start pays; Start again on "Next"
           │   (two players: both sides do all of it)
         CAUTION (21) ──> 24 ──> SONG_SELECT (25; takes input ~1 s later)
           │ Start (difficulty panel), Start
         26 -> 27 -> GAMEPLAY (28; song starts ~5 s later) -> 29 -> RESULTS_DETAIL (30)
```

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

## Timings

Measured on an M3 Pro with build 20260915, before → after `nav.py`:

| | before | after |
|---|---|---|
| Launch → title | 26 s | 20 s (22–25 s with another instance running or starting) |
| Title → MODE SELECT | ~19 s | 12 s (two players 15 s) |
| Title → song select | 38 s | 21–24 s |
| Song select → GAMEPLAY scene | 17.5 s | 2 s (song playing: 7 s) |
| Soft restart → title | 80–120 s (documented) | 8 s |
| Shutdown | ~26 s (from the code) | 0.2 s |

What remains is the game's own loading and animation. On a cold boot 10 s of it is
a wait on the hardware check's E-AMUSEMENT row; the server's answers don't shorten it.

## Two instances at once

- Both keep 120 fps during a song, at ~135–165% CPU each (of 1200%).
- `fps_unlock.selected: 60` is not a cap: windowed, the game follows the display's
  120 Hz. `30` does cap, and drops an instance to ~28% CPU.
- Both play audio through the same output without disturbing each other.

## Troubleshooting

- **Network stuck at CHECKING / no PASELI:** launched without `-icmphook`, or the
  server is down.
- **Boot hangs:** seen once, with no log output after `devicehook: init`. `launch.sh`
  kills and retries once after 20 s of silence.
- **Lost in a flow:** `scene.sh` and `screenshot.sh`, then `restart_inplace.sh`.
- **Logs:** `<instance>/log.txt`; `launch.sh` keeps a clone's previous one as
  `log.prev.txt`. Deaths are in `ddr_hook_crash.log`.
- **Locked Mac / display off:** not tested. `launch.sh` holds `caffeinate -di` while
  the game runs, so the display does not idle off.
