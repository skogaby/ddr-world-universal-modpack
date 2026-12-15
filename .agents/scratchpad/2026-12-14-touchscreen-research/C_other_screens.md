# C — Touch-native inventory of every screen except song select

Research agent C, 2026-12-14. Scope: every scene/screen other than song select (scene 25),
plus the ark operator menu and the modpack's overlay menu. Replaces the rough §7 table of
`docs/touchscreen_native_feasibility.md` (20260721, written before the decomp existed).

Sources:
- the maintainer's decomp of `gamemdx` 20260915 (`decomp:src/gamemdx/...`), plus `decomp:src/arkmdx/units/...`
- Ghidra, programs `gamemdx_20260915.dll`, `gamemdx_20261124.dll`, `gamemdx_20250805_STOCK.dll` and `arkmdxbio2_20260915.dll`, all read-only
- modpack sources and docs (paths relative to the repo)

Conventions:
- Addresses are RVAs (file-relative to `0x180000000`) **@20260915** unless tagged otherwise.
- Scene ids are canonical (`docs/ddr_world_scene_ids.md`).
- Pad bit numbers are the `pad_states` bit numbers explained in §1.1.
- **VERIFIED** means read in the decomp source. Where noted, it was also confirmed in the Ghidra binary. **INFERENCE** means a reasoned guess, or something still to be measured live.

---

## Summary

1. **Every screen in this scope consumes input from one place: `pad_states`.** This is the
   `PadClock` global, a pointer at `0x6f2cf0`. `pads_poll` (`0x23820`) fills it from the ark
   `arkMDXGet*`, panel, 10-key and e-amusement exports.
   - Two models consume it:
     - **(a) actor-poll.** `pad_states->pads[p].trg|rep|hold.on(bit)`, read directly in an
       actor or sequence `onUpdate`. This is the majority.
     - **(b) the `sequence::InputEventDispatcher` framework.** The dispatcher turns the same
       pad holds into `sequence::InputEvent`s for a `Component` tree.
   - Model (b) appears outside song select on only **three** screens: mode select (scene 20),
     the e-amusement login-options card row (scene 19), and dan-course break time (scene 40).
     The result screen's windows reuse the `Component::handleInput` / `InputEvent` plumbing,
     but the sequence polls the pad and builds the event itself.
   - **VERIFIED:** pad layout and polling in `decomp:src/gamemdx/Game/arrow_renderer_draw.cpp`.
     In the binary, `result_windows_pad_input` reads `[pad_states+0x934+side*0x498]` on all
     three builds.
2. **Synthesized buttons (B) work everywhere.** Every consumer reads the pad bits that
   `pads_poll` builds from ark. So the modpack's existing ark-level injection reaches every
   screen in this document:
   - menu override words and SMX provider (`input_manager`)
   - pinpad pulses (`request_pinpad_pulse`)
   - card-scan episodes (`request_card_scan`)

   No game-side hook is needed for B.
3. **Semantic calls (C) are worth it only on a few screens:**
   - mode select: the GridPanel of `StylePanel`s
   - the name-entry keyboard: a cursor index into a 10×5 grid
   - region select: a 3×5 grid plus page arrows
   - result tabs: `result_window_actor_move_index`
   - the modpack's own menu: our code

   Everything else is "tap = START (for side s)", or a short list where B (cursor walk) is
   just as good. One trap (VERIFIED): the name-entry keyboard highlight is **diff-driven
   within one call**. `update_entry_dancer_name` captures `old = cursor` on entry and
   re-labels keys only if the cursor changed *during that call*. Writing the cursor from
   outside leaves the old key lit, so B is the safe way to move the cursor there.
4. **There is no native on-screen PIN pad in the game's e-amusement UI.** VERIFIED:
   - `body_epass_pin` shows a 4-dot `pincode_usr` indicator, an instruction texture and the
     card number.
   - Digits come only from pad bits 9..18 (the ark 10-key, `pads_poll` keys[0..9]).

   A touch PIN pad must be a mod-drawn overlay that actuates through
   `input_manager::request_pinpad_pulse`, per side. `smx-hardware` already has one. The
   **only** native on-screen 10-key in the whole stack is the **operator-menu TenKey page**
   (arkmdx `ArkTestModePage::virtual_45`, `0x524a0` @arkmdxbio2_20260915). That page is
   already touch-aware: it calls `getTouchPanel()->isTouched`.
5. **The ark test menu is natively touch-first.** It has five on-screen touch-button sprites
   (`buttonUp/Down/Left/Right/Enter`). Their positions are percentages, read from the
   settings tree (`common/testButton/testButton*/positionX|Y`, defaults
   (86,5)/(86,21)/(80,13)/(92,13)/(80,21)). It also draws "TOUCH U/D = SELECT ITEM" hints,
   which gamemdx rewrites to button hints. Strategy D (a fake touch device) is plausible for
   the operator menu only.
6. **Hazards that shape the design:**
   - Real money: the payment window, for coin credit and PASELI.
   - Account and security actions: PIN, agreement, dancer name, region, takeover.
   - Per-side attribution: almost every screen after title is per-player. The two entry,
     payment, result and skill windows each read **only their own pad**. A touch must be
     mapped to a side before actuation, and on mode select a START from the wrong side can
     **begin that side's entry** (`player_side_entry_begin`).
   - Countdown `TimerActor` windows on every menu.
   - Network-synchronized matching screens: scenes 45/58 and the matching versions of 52/54.
   - The name collision: e-amusement "touch" (`se_epass_auth_touch`, LoginCard `"touch"`)
     means **tapping a card on the reader**, not the touchscreen.
7. **Cross-build:**
   - Every key RTTI class in this document exists in 20260915, 20261124 and 20250805.
     Exceptions: `LoginCard` and `GradeMedalWindow` are **absent in 20250805**, and the
     `body_login_options` / `login_button_%s` strings are absent there too. The 20250805
     EAPASS_WAIT screen is a different, older flow and needs its own look.
   - Pad layout offsets (`+0x930` pads, `+0x934` trg, stride `0x498`) are identical on all
     three builds (VERIFIED by bytes).

---

## 0. Master table

Legend:
- **Input model:**
  - *Poll* = actor/sequence polls `pad_states`.
  - *IED* = `InputEventDispatcher` → `Component` tree.
  - *Ent* = the `demo::EntryableAdaptor` wrapper's poll.
  - *Ark* = ark-internal.
  - *Ours* = modpack code.
- **Actuation:** B = synthesized button through the existing ark injection; C = semantic call
  or field write.
- **Effort:** S = days, M = 1–2 weeks, L = multi-week.

| canon | Screen | Class (RTTI) | Input model | Interactive elements (buttons) | Proposed touch | Actuation | Effort |
|---|---|---|---|---|---|---|---|
| 1 | Operator / test menu | ark `ArkTestModeInstance` / `ArkTestModePage` | Ark | item list (U/D), value change (L/R), execute (START); on-screen TenKey page; YES/NO pages | tap row = move+execute; tap value ± zones; native TenKey keys | B (menu/test buttons); D spike optional | M |
| 7–13 | Warning, KONAMI, BEMANI, e-amusement, RSA logos, licenses, 20th logo | `Warning`, `SimpleLogo`, `BemaniLogo`, `RsaLogo`, `License`, `AnniversaryLogo` inside `EntryableAdaptor` | Ent | START (coin-gated, bit 27) = begin entry for that side; card on reader (bit 28) = entry by card; coin with no credit (bit 26) = jump to title | tap anywhere = START for the touched side | B | S |
| 14 | Title "Press Start" | `TitleSequence` in `Entryable<…,0>` | Ent | same as 7–13, without the bit-26 skip (`start_key_enabled=false`) | tap anywhere = START (side by touch X) | B | S |
| 15 / 16 / 37 | Attract how-to-play, demo play, advertise | `HowToPlaySequence(true)`, `DemoPlaySequence`, `AdvertiseSequence` in Entryable | Ent | same as 7–13 | tap anywhere = START | B | S |
| 42 | Language select | `PreEntrySequence` + `LanguageWindowActor` | Poll (either pad) | ≤3 languages (U/D/L/R move), START decide; timer | tap language = move + decide | B (≤2 steps) | S |
| 19 | e-amusement entry (root + 2 windows) | `EAmEntryRootSequence` + 2× `EAmEntryWindowActor` (+ `LoginCard` GridPanel) | Poll per side (+ GridPanel `onInput` for login cards) | ~20 sub-screens: login options (3 cards L/R + START), new/transfer choice, PIN ×2, agreement yes/no, profile/credit ready, popups, league report, save result, dancer-name keyboard 10×5, region 3×5 + arrows, takeover, errors | per sub-screen (§3): tap card or button = select + decide; keyboard key taps; region taps; tap-to-advance; PIN via mod overlay | B mostly; C possible for keyboard/region with care | L (M without keyboard/region) |
| 20 | Mode select (solo/duo/battle) + payment windows | `SelectStyleSequence` + `StylePanel` + `GridPanel` + `InputEventDispatcher`; 2× `PaymentWindowActor` | IED for focus, Poll for decide; Poll for payment | 2 rows (main_solo, main_duo / battle_single, battle_double, battle_duo), L/R walks; START decides (first side); payment list U/D + START (money!) | tap a mode panel = focus, tap again = decide; payment: tap item = focus, explicit confirm | C (focus) or B; B for decide; B for payment | M |
| 21 | Caution | `CautionSequence` | none (timed) | nothing | none | — | — |
| 23 | In-flow how-to-play | `HowToPlaySequence(false)` | Poll (either) | START after 5 s = skip (msg `0x103c`) | tap = skip | B | S |
| 26, 27 | Song decided / stage indicator | `SelectMusicTerminateSequence`, `LoadingSequence` | none | nothing | none | — | — |
| 28 / 52 | Gameplay (local / matching) | `DancePlaySequence` / `MatchingDancePlaySequence` + `ControlSpeedActor`, `CoverActor` | Poll per side | no menu or exit. Menu L/R (bits 22/21) = hi-speed change (if option allows); START (bit 23) = toggle lane cover; U/D (24/25, repeat) = move cover | optional: swipe on own lane = cover/speed | B | S (opt-in only) |
| 40 | Dan-course break time | `BreakTimeSequence` + IED + option panel | IED | START (on release) = continue; long START = toggle option panel; U+D together = close options; panel rows | tap = continue; tap "options" zone = toggle; panel rows like song-select options | B (START press+release); C for rows | M |
| 44 | Talent measurement intro | `TalentMeasurementSequence` | Poll per side | START after 5 s, per side → `0x103d` | tap own side = START | B | S |
| 45 / 58 | Matching caution / no-match banner | `MatchingCautionSequence` | Poll (either) | START closes the banner/timer | tap = START | B | S (network) |
| 30 / 54 | Stage result detail | `ResultSequence` + 2× `result::WindowActor` (tabs) + window queue | Poll per side → `Component::handleInput(InputEvent)` for windows | windows phase: START per side fast-forwards a window. Tabs phase: L/R = tab, U/D = scroll tab, START (either) = close; 10-key 1 (bit 10) = e-amusement send; 10-key 5 (bit 14) = GraphTab mode (platinum) | swipe L/R on own half = tab; swipe U/D = scroll; tap tab header = jump to tab; tap window = advance | C for tab jump (`move_index`) or B; B for the rest | M |
| 32 / 56 | Final results | `TotalResultSequence` (+ `SkillWindow`) | Poll | START (either) = advance; per-side START = skill window fast-forward | tap = START (side by X) | B | S |
| 34 | Logout save | `EAmExitRootSequence` | none | nothing | none | — | — |
| 35 | Game over / thank you | `GameOverSequence` | Poll (either) | START or 10 s = advance | tap = START | B | S |
| — | Modpack overlay menu | `src/mods/mod_menu/` | Ours (exclusive consumer) | 4 tabs, 12-row pages, side selector, L/R edit | tap tab, tap row, tap ± halves, swipe scroll; needs a touch open gesture | C (direct model calls) | S–M |

---

## 1. Shared mechanics (load-bearing for every section)

### 1.1 The pad-state block (VERIFIED: decomp + Ghidra on 3 builds)

`pad_states` is a global pointer at `0x6f2cf0` to a `PadClock`:
- `+0x930`: `PlayerPad pads[2]`, 0x498 bytes each
  - `+0` hold
  - `+4` trg
  - `+8` rep
  - `+0xc` rel
  - `+0x10` 29× `PadButton`
- `+0x1260`: `reset_track` (the coin/credit-changed flag)
- `+0x1268`: `now`

Sources: `decomp:src/gamemdx/include/types/PadClock.h` and `.../PlayerPad.h`.

`pads_poll` (`0x23820`) runs every frame and builds 29 button bits per player. Source:
`decomp:src/gamemdx/Game/arrow_renderer_draw.cpp`, which matches the binary decompile of
`FUN_180023820`.

| bit | source | meaning |
|---|---|---|
| 0 | `ark_mdx_get_start` | START (menu) |
| 1 / 2 | `get_left` / `get_right` | menu LEFT / RIGHT |
| 3 / 4 | `get_up` / `get_down` | menu UP / DOWN |
| 5..8 | `get_panel_left/down/up/right` | stage panels L, D, U, R |
| 9..18 | `ark_mdx_get_ten_key` keys[0..9] | 10-key digits 0..9 (PIN code: `'0' + bit - 9`) |
| 19 / 20 | keys[10] / keys[11] | 10-key "00" / "." (ignored by PIN entry) |
| 21 / 22 | `get_right` / `get_left` (mirrors) | gameplay hi-speed (ControlSpeedActor) |
| 23 / 24 / 25 | `get_start` / `get_up` / `get_down` (mirrors) | gameplay lane cover (CoverActor) |
| 26 | `pad_states_commit` (`0x235d0`) | **trg only:** coin/service state changed while credits ≤ 0 |
| 27 | `pad_states_commit` | **trg only:** START trg while credits ≤ 0, OR free play, OR cardless allowed (the "START that can begin a game") |
| 28 | `ark_get_io_eamusement_hold(flags)[pad]` | e-amusement card on reader (only when the entry mode is ready) |

- `pad_states_commit` also **settles opposite directions**: if L+R or U+D are both held, the
  later press loses its trg/rep.
- Repeat cadence is counted in polls inside `pad_button_update` (`0x234d0`): first repeat at
  count 20, second at 30, then every 2. At 60 Hz that is ~333 ms, then ~167 ms, then every
  ~33 ms.
- `rep` also fires on the press edge.

Implications for B (synthesized presses), all VERIFIED:
- Screens that read `trg` need one press edge.
- Screens that read `rep` (keyboard, region, payment, PIN-cancel combos) also accept one edge
  per press.
- Multi-step walks need ≥1 released poll between presses.
- Never synthesize bits 26–28 by hand:
  - 27 is derived from START plus credit state.
  - 26 is derived from the coin counters.
  - 28 is the card reader; it is only reachable through `request_card_scan`.

### 1.2 The InputEventDispatcher framework (VERIFIED)

Source: `decomp:src/gamemdx/Game/Sequence/sequence__InputEventDispatcher.cpp`.

- `InputEvent` (0x30 bytes):
  - `+0x00` `std::set<int> keys`
  - `+0x20` `player_side`
  - `+0x24` `counter`
  - `+0x28` `is_pressed` (default true)
  - Constructor `KeySet::KeySet(key, player)` at `0x4cbb0`.

  This settles open question 4 of the feasibility doc: `+0x20` is the **player side**,
  `+0x24` is a "handled" counter, and `+0x28` is a pressed flag. None of them are coordinates.
- `InputEventDispatcher::onUpdate` (`0x4d1d0`) works per enabled player
  (`player_enabled[2]` at `+0xe8`):
  - Key groups: menu codes 0..4 (0 START, 1 L, 2 R, 3 U, 4 D) and 10-key codes 9..19.
  - Edge classes: `code` (press), `+0x20` (release after press), `+0x40` (long press begins),
    `+0x80` (long press released).
  - Two-key chords become one event with two keys.
  - **Long-press-enabled keys fire their plain code on RELEASE.** `long_press_enabled[0] =
    true` is set in the constructor (`0x4cdf0`), so **START is release-triggered on IED
    screens**. A synthesized START for an IED screen needs press **and** release.
  - Events go to `handleInput` (`0x4d1a0`), which calls the set callback (`+0xc8`).
  - A per-player `selectmusic::InputLock` (0.2 s) gates the 10-key group and long-press
    auto-repeat after each event.
- `input_event_fire_on_key(event, code, fn)` (`0x460f0`): fires `fn` once (via
  `input_event_fire_once` `0x461e0`, guarded by `counter`) when the event's key set is
  exactly `{code}`. `input_event_fire_on_key_pair` (`0x50b20`) is the two-key form.
- **Semantic injection (C-lite) is possible:** build an `InputEvent` with `KeySet::KeySet`
  (`0x4cbb0`) and call a component's vtable slot 4 (`handleInput`) on the game thread. The
  sequence code does exactly this itself:
  - ResultSequence state 18
  - TotalResult state 5
  - EAmEntryWindowActor EAPASS_WAIT

  It adds nothing over B on screens where the sequence polls the pad itself, because the
  poll comes first.
- `GridPanel` (`decomp:src/gamemdx/include/types/sequence/GridPanel.h`):
  - Fields: `cur_index +0x168`, `prev_index +0x16c`, `dirty +0x170`, `wrap +0x12c`,
    `columns +0xc4`.
  - `handleInput` (`0x49010`) forwards the event to the current child, then registers the
    step callbacks under codes 3/4/1/2.
  - `onUpdate` (`0x4bd90`) clamps the index; if `dirty`, it only calls `selectQuietly()` on
    the new child — it **does not deselect the old one**.
  - `find_nearest_valid` (`0x49850`).
  - **Writing `cur_index` directly is therefore not a clean "select item i".** Prefer the
    owner's step helpers (B-equivalent) or replicate deselect-old / select-new. INFERENCE:
    `update_selection` (an ItemLayout helper) is that pair.
- Component geometry (VERIFIED):
  - `+0x88/+0x90` relative x/y, as doubles, despite the header naming them as pointers
  - `+0xa0/+0xa8` width/height
  - `Component::world_pos` (`0x467a0`) accumulates the parents
  - `in_view` (`0x46a90`)

  `StylePanel::onUpdate` (`0xae7e0`) places its clip at `world_pos + size/2`, so for
  framework screens **component rects are on-screen rects in the 1280×720 virtual space**.
  The select-style grids use `grid_screen_size` = (1280, 720) at `0x46ede8`, and the title
  corner text is set at x=1270. A touch router can hit-test them by walking the tree.

### 1.3 Small-screen layouts (VERIFIED, hazard for static rects)

Several roots branch on `screen_state_query()` ∈ {0, 1}:
- `title_root`: scale 0.8 at (127, 71)
- `select_mode_root`: scale 0.75 at (160, 90)

Static hit tables must apply the same transform. Component-tree rects (§1.2) are computed
independently of that clip scale. INFERENCE: on small-screen layouts the panels' clip
positions and the scaled root may disagree, so verify live on a small-screen configuration
before trusting either.

### 1.4 Side attribution (applies to every per-player screen)

- Windows owned per side read only `pad_states->pads[player]`:
  - `EAmEntryWindowActor` (`+0x110` player)
  - `PaymentWindowActor` (`+0xa0`)
  - `result::WindowActor` (`+0x58`)
  - every result `IWindow` (it compares `InputEvent.player_side` with its own side field)
- INFERENCE (needs live capture): these windows sit on their player's half of the screen, so
  the natural rule is **touch X < 640 → P1, else P2**. Clamp to entered sides, and
  never actuate for a side that is not entered unless the screen is an entry screen.
- Exclude the multiplayer bot phantom side (AGENTS.md cross-cutting rule).

---

## 2. Boot / attract band (canonical 7–16, 37) — `demo::EntryableAdaptor`

**Evidence (VERIFIED):**
- `decomp:src/gamemdx/Game/Sequence/Demo/EntryableAdaptor.cpp`: step `0x7f8f0`.
- `decomp:src/gamemdx/Game/Sequence/sequence__TransitionSequence.cpp`, the `create_next`
  switch (1-indexed cases):
  - Warning, License, Title, DemoPlay and Advertise are `Entryable<T,N>`.
  - The KONAMI / e-amusement logos, BEMANI, RSA, 20th logo and attract HowToPlay(true) are
    `EntryableAdaptor(child, true)`.
  - Title is `Entryable<TitleSequence, 0>`, so `start_key_enabled = false`.
- The wrapped sequences (`TitleSequence::onUpdate 0x83970`, logos, warning, license, demo,
  advertise `0x7e020`) read **no input** themselves.

**What input does:**
- While the ark mode ≠ 6, participation is available and the shop is not closing, for each
  side not yet entered:
  - card hold (bit 28) → `SYS_CARD`, `player_entry_kind = 2`
  - **trg bit 27** (coin-gated START) → `X_sys_OK1`, `player_entry_kind = 1`
- Once anyone has entered and the stage is idle: `ark_core_event_log_request_game_start`,
  next scene, end with 1-indexed `0x2a` (canonical 41, start → language).
- With `start_key_enabled`: `entry_adaptor_bits` (row-0 trg) bit 26 → `broadcast 0x1007`,
  end with `0xf` (canonical 14, title). This is "coin in, but not enough credit".

**Selection model:** none.

**Layout:**
- Full screen.
- Title corner texts at (10, 4) and right-aligned at 1270 (VERIFIED): "PAIRING", "MATCHING
  GROUP", probe name.

**Touch:** tap anywhere = START for the touched side.
- Actuation: **B** (START press through the menu-override path; bit 27 is derived
  automatically when credit or free play allows).
- Effort: **S**.

**Hazards:**
- A tap begins a credit-consuming session. Use the same gating as a physical START (the game
  already gates on credit); optionally require a hold.
- Card entry must stay physical or come from the explicit `request_card_scan`.

---

## 3. e-amusement entry — scene 19 (`EAmEntryRootSequence`, `EAmEntryWindowActor` ×2)

**Evidence (VERIFIED):**
- `decomp:src/gamemdx/Game/Sequence/Entry/EAmEntryRootSequence.cpp`:
  - build `0x84f60` creates the two per-player windows
  - step `0x85af0`; the root takes no input
- `decomp:src/gamemdx/Game/Sequence/Entry/league_status_build.cpp` (the window actor's
  code):
  - `EAmEntryWindowActor::onUpdate` (`0x88560`) indexes a **step table by the ark
    entry-flow scene id** (the pad's scene).
  - Each step is a member that polls **its own player's pad**.
  - Header: `decomp:src/gamemdx/include/types/sequence/entry/EAmEntryWindowActor.h`.
  - The `DancerNameEntry` view of the same object: `decomp:src/gamemdx/include/types/DancerNameEntry.h`.

Global rule in `onUpdate`: while the first stack is at 0 or 0x3c and the player has not
entered by card, `hold bit 28` → `se_epass_auth_touch`, entry kind 2 (card).

Step table (index = entry-flow scene → function @20260915 → input):

| scene | step fn | input (own pad) | touch proposal |
|---|---|---|---|
| 0 NOENTRY | `update_entryflow_noentry` `0x896c0` | decide on START when entered by button | tap own half = START |
| 1 EAPASS_WAIT | `update_entryflow_eapass_wait` `0x89ca0` | **login-options card row**. A `GridPanel` (1 column, spacing (−28, 0)) of 3 `LoginCard`s: `nonlogin` (guest), `cardless` (2D code; enabled only when `allow_cardless_label`), `touch` (e-pass on the reader). L/R → `GridPanel` `onInput(InputEvent(1/2, p))` + `se_common_move_02`; START → `onInput(InputEvent(0, p))`, then `login_choice` (`+0x1b8`): 0 = guest (scene result), 1 = cardless (state 9), 2 = touch-the-reader (state 7). State 8 (reader prompt): DOWN (bit 4) = cancel. Card hold at any time = auth | tap a card = focus it (B: ≤2 L/R steps); tap focused card = START. Rects from the panel's components (§1.2: the panel at actor `+0x1a8`, built from `alignment_dummy`) |
| 4 NEWEAPASS_SELECTFLOW | `update_new_eapass_select_flow` `0x8b8d0` | L = sign up (`choice=1`), R = transfer (`choice=2`), START after 1 s = decide (`+0x1bc`) | two tap targets (left/right buttons) |
| 5 transfer | `transfer_window_step` `0x8c320` | shows the 2D code and card number; START after 4 s = continue | tap = START |
| 6 NEWEAPASS_INPUTPASSWORD | `update_entryflow_neweapass_inputpassword` `0x8ce70` | 10-key digits ×4, then again to confirm. Rejects 0000…9999 repeats and mismatches. Cancel combos as below | **mod overlay pinpad** → `request_pinpad_pulse` |
| 9 entry guide | `entry_guide_step` `0x8eb60` | START | tap |
| 10 ALREADYEAPASS_INPUTPASSWORD | `update_entryflow_alreadyeapass_inputpassword` `0x8ed90` | trg bits 9..18 → `pin[i] = key+0x27` ('0'..'9'); 4 digits → network lock → send. START = show the card number; **rep START + trg RIGHT = cancel**; LEFT = clear the PIN. Plays `vo_enter_pin`. Body `body_epass_pin` (`epass_pin_body_open` `0x8fd90`) | overlay pinpad + "clear" / "cancel" buttons (cancel = synthesize START-held + RIGHT) |
| 14 AGREEMENT | `update_entryflow_agreement` `0x90160` | L/R toggle yes/no (`btn_yes_no_usr` labels), START once "yes" has played = answer | two targets (YES/NO); require an explicit tap on YES |
| 15/16/17 newsave / load / guestcreate | `0x90a90` / … | none (network) | none |
| 18 CREDIT_READY | `update_entryflow_credit_ready` `0x93cf0` | START (or the window timing out) closes the profile window | tap = START |
| 19/20, 48–50 PASELI check / result | `paseli_check_step`, `update_sub_window_paseli_result` | START / timeout | tap |
| 21/22 MODESELECT | `0x94080` | START closes; sub-states: league window (`0x16`), e-amusement popups (`0x1b`, `eam_popup_window_step` `0x97410`), league status (`0x22`, `league_status_step` `0x980b0`); `states_step_wait_pad` `0x97310` (START or 10 s) | tap = START (advance popup) |
| 27 GAMEMODE | `update_entryflow_gamemode` `0x94d80` | save-result window: START after 0.5 s / 2 s or auto at 1.5 s / 3.5 s; guide `0x2b`: START | tap |
| 39–41 terminate | `update_main_window_eapass_terminate` `0x958d0` | START or timeout | tap |
| 42–47, 54, 58–59, 67 errors | `update_sub_window_connection_error` `0x96440` | START / timeout | tap |
| 60 title / 61 close | `entry_window_title_step` `0x9ca50`, `name_entry_close` `0x9ceb0` | none | — |
| 62 takeover | `update_take_over` `0x9d0d0` | START | tap |
| 63 **dancer name** | `update_entry_dancer_name` `0x9d8d0` | **on-screen keyboard**, 50 keys `keyboard_usr/keyNN_usr` (`key_name` `0x9f7d0`: NN = index+1, `_decision`, `_back`). Cursor `+0x1fc`, name `+0x1ec`, length `+0x1f8` (8 max). `rep` L/R = ±1, U/D = ±10 (wraps mod 50, skips null and same-char cells; L-held + rep R also counts as down). START on a key types it; `_back` erases; `_decision` → confirm window (START) → taboo check | **tap a key = walk the cursor (B) + START**. A direct cursor write is unsafe (see trap). Multi-cell keys: the target is the first cell of that char |
| 64 region | `eam_entry_window_actor_update_select_region` `0x9f8d0` | region grid **15 per page, 3 columns × 5 rows** (`region%02d_usr`, `update_keyboard_view` `0xa1440`); row 1/2 = left/right page arrows (`page_l_usr` / `page_r_usr`, `update_page_arrows` `0xa1000`); `rep` U/D/L/R; START = take the region (`score->area_code`) or turn the page | tap region = walk + START; tap arrow = page |

**Keyboard trap (VERIFIED).** `update_entry_dancer_name` stores `old = self->cursor` at
entry. After `inputName` it re-labels the keys (`loop_off` on the old key, `loop_on` on the
new) **only when the cursor moved inside that call**. An external write between frames
changes `cursor` with `old == cursor` on the next call, so the highlight never moves (the
diff-driven display trap from `learnings.md`). Use B: compute the shortest walk on the 10×5
wrap grid (with the same skip rule) and pulse L/R/U/D. Alternatively, write the cursor
**and** re-label both keys yourself — the clip names are known — but that is more fragile.

**Selection models:**
- login cards: GridPanel index `+0x168` on the panel at actor `+0x1a8`
- keyboard cursor `+0x1fc` (0..49)
- region `i200 +0x200` (index on page), `cursor_row +0x204` (0 regions, 1 left arrow,
  2 right arrow), `page_index +0x208`, codes vector `+0x210`

**Layout:**
- Body clips: `body_login_options`, `body_epass_pin`, `body_epass_name`, `body_epass_area`,
  `body_transfer`, …
- They load into `kbLayer` (`+0xc8`) per window, positioned per side.
- Positions need live capture: read the clip positions with
  `afp_layer_mc_refer` + `afp_mc_get_param` from the named clips.
- Login cards are Components, so their rects come from the tree (§1.2).

**Touch-native PIN pad:** none exists in this UI (VERIFIED; see the Summary). The digit
path is ark 10-key → `pads_poll` bits 9..18, so `input_manager::request_pinpad_pulse(side,
key)` (already cabinet-proven for the SMX overlay) is the correct actuation.

Security on a shared screen:
- The game echoes only dots.
- The overlay must:
  - not highlight the pressed digit (or only a neutral flash)
  - never log digits
  - send pulses only to the side that owns the PIN window (`EAmEntryWindowActor.player`)
- Optionally offer a shuffled layout.

**Hazards:**
- account creation (agreement, PIN set, name, region)
- network locks (`ark_network_lock` around sends: do not spam START while a lock is pending)
- per-window `TimerActor` timeouts
- on 20250805 the EAPASS_WAIT step has no `LoginCard` row (RTTI and strings absent): a
  different layout to re-RE

**Effort:**
- **M** for tap-to-advance, login cards and the overlay PIN pad
- **+M** for keyboard and region tap-to-select

---

## 4. Language select — scene 42 (`PreEntrySequence` + `LanguageWindowActor`)

**Evidence (VERIFIED):** `decomp:src/gamemdx/Game/Sequence/Entry/LanguageWindowActor.cpp`.
- step `0xa5250`
- `SetItems` `0xa5870`
- `lang_select_switch` `0xa5cb0`
- `PreEntrySequence::onUpdate` `0xadd60` hosts it

**Input:**
- State 3: `triggered(n)` = **either pad's** trg; directions 3/4/1/2 → `lang_select_switch`.
- `sel >= 0 && START` → decide; timer idle → cancel.
- The movie is `lang_root` (resource 17); up to 3 language clips (jpn/eng/kor…), `sel` at
  `+0xc0`.

**Touch:** tap a language clip = move (≤2 steps of B) + START.
- No side attribution needed: it is cabinet-wide.
- Layout: the three item clips under `lang_root` need live capture.
- Effort **S**.

---

## 5. Mode select — scene 20 (`SelectStyleSequence`, StylePanels, PaymentWindowActor ×2)

**Evidence (VERIFIED):** `decomp:src/gamemdx/Game/Sequence/Entry/show_bottom_clips.cpp`.
- `onInitialize` `0xaece0`, `onUpdate` `0xb0bf0`
- `player_side_entry_decide` `0xb2a20`, `player_side_entry_begin` `0xb2d40`
- `register_page_callbacks` `0xb0640`
- `StylePanel` ctor `0xae150`, `select` `0xae920`

**Structure:**
- root `GridPanel` (vertical, `use_y_axis = 1`, size 1280×720) at `+0x228`
- two row GridPanels `mode_row +0x238` and `battle_row +0x240`
- StylePanels:
  - `main_solo` (tag SOLO)
  - `main_duo` (tag DUO)
  - `battle_single`, `battle_double`, `battle_duo` (tag Battle)
- Each panel's size comes from clip `mode_main`; the row margin is `main_usr.y − h/2`, the
  spacing 10.
- `InputEventDispatcher` at `+0xf8`, both players enabled, callback →
  `register_page_callbacks`. LEFT → `refresh_current_slot` (`0xb0a50`); RIGHT →
  `advance_node_if_last` (`0xb0b10`). The two rows behave as one paged list: walking past
  the end of row 1 enters row 2, subject to a buffer flag.
- Focus change → `StylePanel::select(true)` → the panel's callback sets the style
  (`+0x248`/`+0x24c`) and `battle_flag +0x288`, then `show_bottom_clips`, then the voice.
- **Focus is the selection; START commits.**

**Decide:**
- `player_side_entry_decide` polls `pads[*].trg` bit 0 directly. It ignores START when
  either pad's L/R is triggered in the same frame.
- Behaviour depends on the mode and on which sides have started:
  - When both sides have started, START commits only in mode 1, from either side.
  - In mode 1, the first START begins **every** side.
  - Otherwise START from a side that has not started begins that side, unless the other side
    has already started — then the decide is attributed to the other side.

**Payment windows (`PaymentWindowActor`):**
- `decomp:src/gamemdx/Game/Sequence/Entry/sequence__entry__PaymentWindowActor.cpp`:
  `onUpdate` `0xa8c50`, `move_cursor` `0xac7c0`, `items_setup` `0xaad10`.
- A per-side vertical list of up to 4 items (`types` vector `+0xa8`, `cursor +0xc8`) plus a
  "return" button (`cursor = −1`).
- `rep` UP or LEFT = up; `rep` DOWN or RIGHT = down; START = buy or choose:
  - credit item: consumes coin credit or adds `g_cf3334`
  - PASELI premium
  - free modes → `payment_mode`
- Opened by message `0x1015` per side.

**Touch:**
- Tap a StylePanel = focus.
  - C: walk via repeated `register_page_callbacks` steps, or B: LEFT/RIGHT pulses (≤4).
  - Tap again, or a dedicated "GO" target = START **attributed to the touching side**.
  - Rects come from the component tree (§1.2): `root_grid → rows → StylePanels`.
- Payment: tap item = cursor walk (B); **require a second explicit tap or a confirm** before
  START on any money item.

**Hazards:**
- money (PASELI, coin credit)
- side attribution can begin entries (the decide rules above)
- the TimerActor countdown (scene ends with "Timeout")
- battle-row visibility is conditional (`change_normal_usr` / `change_battle_usr` clips gated
  on pairing state)

**Effort:** **M**.

---

## 6. Caution (21), in-flow how-to-play (23), stage band (26, 27), logout (34)

- **Caution** `CautionSequence::onUpdate` `0x83fd0`: purely timed (0.5 s, `loop`, 2.5 s,
  `out`). **No input** (VERIFIED). Touch: nothing to do.
- **How-to-play (23)** `HowToPlaySequence(false)`, step `0x802f0`: after 5 s a START on
  either pad sends `0x103c` (skip). Touch: tap = START. Actuation **B**, effort **S**.
- **SelectMusicTerminate (26)** and **LoadingSequence (27)**: no input in the decomp.
- **EAmExitRootSequence (34)** (`0xa4c30`): no input.

---

## 7. Gameplay — scenes 28 / 52 (`DancePlaySequence`, `MatchingDancePlaySequence`)

**Evidence (VERIFIED in the decomp; partial-decomp caveat):**
- `DancePlaySequence.cpp` and `GamePlayActor.cpp` read only `pad_states->now` (the clock) —
  no menu input.
- **No hold-START exit, pause or in-game menu** exists in the stock gameplay code paths. The
  modpack's quick-restart/fail gestures are mod-side (10-key triples;
  `docs/quick_restart_fail_speedup_research.md`).
- `NetworkPauseActor` (`0x579a0` / `0x579c0`) only calls network-pause callbacks; it takes
  no input.
- Only two menu-button consumers exist during play, both per side, each optionally reading
  the other pad (flag):
  - `ControlSpeedActor::onUpdate` `0x56dc0`: trg bit 22 (LEFT mirror) / 21 (RIGHT mirror) →
    msg `0x1042` with the new hi-speed, if the option snapshot allows (`get_1b0` /
    `get_1a8`).
  - `CoverActor::onUpdate` `0x682a0`: trg 23 (START) toggles the cover (`0x1040`,
    0.2 s debounce); rep 24/25 (UP/DOWN) move it (`0x1041 ∓1`).

**Touch:**
- Default **off**: touches during play are accidental, and the screen sits behind the
  dancer.
- Optional opt-in gestures:
  - vertical swipe on own lane area = cover up/down
  - double-tap = cover toggle
  - horizontal swipe = speed step
- Actuation **B** (menu buttons map to the mirror bits automatically). Effort **S**.
- These are stock features, so there are no score-integrity implications. Still keep the
  `multiplayer_bot` phantom-side exclusion.

**Talent measurement (44)** `TalentMeasurementSequence` step `0x65d30`: after 5 s, START per
side → `0x103d` (player as data). INFERENCE: skips the intro. Tap own side = START,
**B**, **S**.

---

## 8. Dan-course break time — scene 40 (`BreakTimeSequence`)

**Evidence (VERIFIED):** `decomp:src/gamemdx/Game/Sequence/Dance/sequence__dance__BreakTimeSequence.cpp`.
- step `0x51ac0`, `register_input` `0x51c70`
- open/close options `0x51d80`, close window `0x51e40`

**Input:** IED, both players. `register_input` registers:
- **UP+DOWN chord** (`fire_on_key_pair` 3, 4) → rewrite the event to key `0x10` → close the
  option panel if it is open
- the option panel's own callbacks (`p78`, when enabled) — the same kind of option rows as
  song select
- **long-press START** (`0x40`) → rewrite to `0x12` → toggle the option panel
  (`se_common_window_in` / out)
- **START** (code 0; release-triggered, §1.2) → `break_time_close_window` → continue to the
  next stage

**Touch:**
- tap a "continue" area = START (press + release)
- tap an "options" affordance = long START (hold > the long-press threshold, INFERENCE
  ~500 ms) or C: call the toggle directly
- option rows: reuse the song-select OptionPanel controller (other agent's area)

Effort **M**.

---

## 9. Stage result — scenes 30 / 54 (`ResultSequence`, `result::WindowActor`, result windows)

**Evidence (VERIFIED):** `decomp:src/gamemdx/Game/Sequence/Result/sequence__result__ResultSequence.cpp`.
- `onUpdate` `0xbc160`
- `result_windows_pad_input` `0xbf570`: binary-verified; same bytes on 20261124 (`0xbf350`)
  and 20250805 (`0xb5d20`)
- `result_window_move_side` `0xbf620`, `result_window_scroll_side` `0xbf710`

`decomp:src/gamemdx/Game/Sequence/Result/sequence__result__WindowActor.cpp`:
- tab-bar build `0xc3c40`, refresh `0xc5470`
- `result_window_actor_move_index` `0xc6270`, `result_window_scroll_current` `0xc6310`

**Phases (ResultSequence state machine):**
- **State 18, the window queue.** The queue holds the deferred windows: Rankup, Unlock,
  SkillUnlock, GradeUnlock, GradeMedal, Skill, GalaxyBrave*, ExtraSavior. Each element is a
  per-side pair. For each side whose window exists, `pads[side].trg` bit 0 →
  `window->handleInput(InputEvent(0, side))`.

  Every window's `handleInput` checks `ev.player_side == window side` and that its loop
  label has been reached (IAnimation slot 2), then `fire_on_key(0)` → `scheduler_update(+10 s
  or +60 s)`, i.e. **fast-forward**.

  RVAs:
  - ExtraSavior `0xd0590`
  - GBClearState `0xd5500`
  - GBFlare `0xd75e0`
  - GBNewTrial `0xd8e10`
  - GBUnlock `0xdadc0`
  - GalaxyBrave `0xdccc0`
  - GradeMedal `0xde830`
  - GradeUnlock `0xe09b0`
  - Rankup `0xe1850`
  - SkillUnlock `0xe2b60`
  - Skill `0xe4900`
  - Unlock `0xe9580`

  Container windows (GalaxyBrave, Skill, ExtraSavior) first forward the event to the front
  of their own queue.
- **State 20, tabs.** While the timer window is active and no START is pressed:
  `result_windows_pad_input`, per side:
  - L/R (trg 1/2) = previous/next tab (`move_index ±1`, clamped, `se_result_window_switch`
    or `se_common_error_a`)
  - U/D (trg 3/4) = scroll the current tab (`ScrollEntry +0x138` within `[+0x13c, +0x140]`)

  START on either pad = close (`se_common_decide_a`) → state 21.
- **State 29:** START either or 3 s. Late states: START during the extra shutter loop skips
  to `out`.
- **Also during the tabs phase (WindowActor refresh):**
  - **10-key 1 (trg bit 10)** on the actor's own side, when `save_wait_flag` etc. allow →
    `se_result_eamusement_send`, the `eamu_%dp_usr` clip goes to "saved", and the stage
    record gets `save_without_wait = true`.
  - **GraphTab** `onUpdate` `0xee2b0`: 10-key 5 (trg bit 14) cycles the graph type
    (platinum members only).

**Tabs:**
- `WindowActor` fields:
  - `+0x88` tabs (`TabComponent` subclasses: Calorie, Graph, League, Measurement, Playdata,
    Rival, Skill; the list varies by play)
  - `+0xc8` `tab_index`
  - `+0xd0` the tab-kind vector
  - `+0x78` tab panel (a GridPanel at clip `tab_%dp_usr` with a `TabHeader` per tab)
  - `+0xa8`/`+0xb8` arrow sprites
- The current tab follows `dummy_tab_usr`.
- Chosen-tab persistence: message `0x1003` writes it to the score
  (`flagged_result_tab` / `unflagged_result_tab`).

**Touch:**
- horizontal swipe on own half = tab ∓1 (B: L/R)
- tap a tab header = jump: **C** `result_window_actor_move_index(actor, target − cur)`, then
  `needs_refresh` handles the visuals (this path is not diff-trapped: it sets `+0x69`)
- vertical swipe = scroll (B: U/D)
- tap own window during the queue phase = START for that side
- a "continue" tap = START (either side; it closes both sides)

Optional e-amusement "send now" target (10-key 1 pulse via `request_pinpad_pulse`, per side).

Layout:
- `result_root` clips `window_%dp_usr`, `tab_%dp_usr`, `eamu_%dp_usr`, `title1..3_usr`
- skill windows at `skill_root` `skill_%dp_usr`
- positions need live capture

**Hazards:**
- START closes **both** sides' tabs. A tap on one half should not steal the other player's
  reading time: require a deliberate "continue" target, or use START only when the touching
  side is the only entered side.
- Matching results (54) are network-paced.
- The e-amusement send changes save timing (not integrity).

**Effort:** **M**.

---

## 10. Final results (32 / 56) and game over (35)

- **TotalResultSequence** `onUpdate` `0xca1d0`
  (`decomp:src/gamemdx/Game/Sequence/Result/total_result_populate.cpp`):
  - state 3 advances on the timer or START from either side
  - state 5 forwards per-side START to the side's `SkillWindow` as `InputEvent(0, side)`
    (fast-forward)

  Touch: tap = START (side by X). **B**, **S**.
- **GameOverSequence** `onUpdate` `0xb41c0` (`decomp:src/gamemdx/Game/Sequence/GameOverSequence.cpp`):
  state 2 advances on START from either pad or after 10 s (or after `end` + 5 s). Tap = START.
  **B**, **S**.
- **ExtraActor** (extra-stage stars on the result screen) step `0xb6680`: START skips to
  `loop_try`. Tap = START.

---

## 11. Matching caution — scenes 45 / 58 (`MatchingCautionSequence`)

Step `0xa6a40` (VERIFIED):
- state 3: while the caution movie is before `out`, START from either pad (or the timer
  window ending) closes the TimerActor and plays `out`
- state 1 decides "no matching" (banner)

Touch: tap = START. **B**, **S**. Hazard: network-paced; do not let a stray tap dismiss the
"no match" notice before both players have seen it.

---

## 12. Operator / test menu (canonical 1; ark)

**Evidence (VERIFIED, arkmdx decomp `decomp:src/arkmdx/units/`):**
- `ArkTestModeInstance.cpp`:
  - `virtual_14`: menu draw, with hints "TOUCH U/D = SELECT ITEM", "TOUCH ENTER = EXECUTE"
    and tag `"UDE"`
  - `fn_f7e0`: touch-button positions, percent defaults Up (86,5), Down (86,21),
    Left (80,13), Right (92,13), Enter (80,21), overridable from
    `common/testButton/testButton{Up,Down,Left,Right,Enter}/positionX|Y`
  - sprites `buttonUp/Down/Left/Right/Enter` drawn when the tag string contains the letter
    (`ArkTestModePage.cpp` `fn_406b0` `0x406b0`)
- The item cursor lives in the property tree (`itemCursor`, written by `fn_5f20`).
- **On-screen TenKey page:** `ArkTestModePage::virtual_45` (`0x524a0`,
  `ArkTestModePage-0x4ff20.cpp`). It is an 11-key grid: 0–9 and DEL, at percent coordinates
  from x0 = 78 %, y0 = 21 %, keys ~75 px. When `getTouchPanel()->isTouched`, `fn_43fd0`
  (`0x43fd0`) maps the touched sensor index → key; otherwise a cursor drives it.
- gamemdx rewrites the TOUCH hints to buttons. The hint strings are present in all three
  gamemdx builds:
  - `0x2e0e38` @20260915
  - `0x2e0e18` @20261124
  - `0x2c1bf8` @20250805
- In arkmdxbio2_20260915: "TOUCH U/D = SELECT ITEM" at `0x104970`, "testButtonUp" at
  `0x104a98`, "buttonEnter" at `0x105038`.

**Input on MDX:** test/service buttons and, per the rewrite table, PLAYER1 LEFT/RIGHT and
START. The modpack's MdxHWIO dispatcher injection reaches ark consumers
(`docs/touchscreen_native_feasibility.md` §3.1).

**Touch:**
- **B** first: tap row = walk (U/D) + START; tap value zones = L/R.
- **D spike:** implement a fake `ArkTouchPanel` (`getTouchPanel` +0x228, `v02(index,
  state[12])` sensor array, `isTouched`) and a `TouchCalibrator` (+0x260) to light up the
  native touch buttons and the TenKey page.

  Caveat: the feasibility doc found the `+0x88` touch slot never written on MDX, yet this
  code dereferences `getTouchPanel()`. INFERENCE: a no-IO stub object is installed — needs a
  check.

**Hazard:** operator settings persist — keep it opt-in. Effort **M**.

---

## 13. Modpack overlay menu (`src/mods/mod_menu/`)

**Evidence (VERIFIED):**
- `src/mods/mod_menu/mod.rs` (doc header)
- `src/mods/mod_menu/input.rs`: `handle_exclusive_input`, `switch_tab`, `navigate`,
  `activate_selected(to_on)`, `try_switch_player_side`, repeat thread
- `src/mods/mod_menu/render.rs` layout constants (1280×720):

| element | geometry |
|---|---|
| modal | x 60, y 60, w 1160, h 600 |
| tabs | text from x 100, spacing 260, y 116; indicator 220×4 at y 146 |
| rows | 12 visible, start y 156 (PLAYER tab: y 190, its first band holds the side selector at y 156), row height 34, selection bar x 76 w 1128 |
| scrollbar | x 1200, track y 152 h 416 |
| footer | description y 582, hints y 614 |

**Input today:**
- open/close = 10-key 0 ×3 within 1.25 s
- 10-key 1/3 = tab
- menu U/D = row, L/R = edit (START held = coarse step)
- the menu is `input_manager`'s exclusive consumer and suppresses game input

**Touch:**
- Open: a touch-only gesture, e.g. a long-press in a screen corner or a three-finger tap.
  Do not use "tap anywhere": it collides with tap-to-START everywhere.
- While open, the touch router must be **exclusive** too (mirror `set_exclusive_consumer`).
- Interactions:
  - tap tab = `TabNav::set_active`
  - tap row = set the Navigator's selection
  - tap left/right half of the value = `activate_selected(false/true)`
  - vertical swipe = page scroll (`follow_scroll`)
  - drag on a scalar = repeated steps
  - tap the side selector = `try_switch_player_side`
  - tap outside the modal = close
- **C** (our code, pure model in `model.rs`, host-testable). Effort **S–M**.
- Rows are rebuilt on edits; re-hit-test after each rebuild.

---

## 14. Anchors

### 14.1 RTTI presence (Ghidra `search_strings`, TypeDescriptor name string addresses)

Every name was also checked for presence in all three programs.

| RTTI | 20260915 | 20261124 | 20250805_STOCK |
|---|---|---|---|
| `.?AVInputEventDispatcher@sequence@@` | `0x482130` | `0x482e30` | `0x4491f0` |
| `.?AVGridPanel@sequence@@` | `0x481ee8` | `0x482be8` | `0x448fa8` |
| `.?AVComponent@sequence@@` | `0x481620` | `0x482320` | `0x4486e0` |
| `.?AVEntryableAdaptor@demo@sequence@@` | `0x47f3c8` | `0x4800c8` | `0x446708` |
| `.?AVTitleSequence@demo@sequence@@` | `0x484090` | `0x484d90` | `0x44a6d0` |
| `.?AVHowToPlaySequence@demo@sequence@@` | `0x483f80` | `0x484c80` | `0x44a5c0` |
| `.?AVAdvertiseSequence@demo@sequence@@` | `0x483e60` | `0x484b60` | `0x44a4a0` |
| `.?AVDemoPlaySequence@demo@sequence@@` | `0x483f48` | `0x484c48` | `0x44a588` |
| `.?AVEAmEntryRootSequence@entry@sequence@@` | `0x4841c8` | `0x484ec8` | `0x44a808` |
| `.?AVEAmEntryWindowActor@entry@sequence@@` | `0x4844e8` | `0x4851e8` | `0x44aa58` |
| `.?AVLoginCard@entry@sequence@@` | `0x484528` | `0x485228` | **absent** |
| `.?AVPaymentWindowActor@entry@sequence@@` | `0x484c20` | `0x485920` | `0x44b120` |
| `.?AVLanguageWindowActor@entry@sequence@@` | `0x484830` | `0x485530` | `0x44ad30` |
| `.?AVPreEntrySequence@entry@sequence@@` | `0x484d18` | `0x485a18` | `0x44b218` |
| `.?AVSelectStyleSequence@entry@sequence@@` | `0x4855a8` | `0x4862a8` | `0x44baf8` |
| `.?AVStylePanel@entry@sequence@@` | `0x4855e8` | `0x4862e8` | `0x44bb38` |
| `.?AVCautionSequence@entry@sequence@@` | `0x484148` | `0x484e48` | `0x44a788` |
| `.?AVMatchingCautionSequence@entry@sequence@@` | `0x4848b0` | `0x4855b0` | `0x44adb0` |
| `.?AVEAmExitRootSequence@entry@sequence@@` | `0x4847f0` | `0x4854f0` | `0x44acf0` |
| `.?AVDancePlaySequence@dance@sequence@@` | `0x482ee8` | `0x483be8` | `0x449538` |
| `.?AVControlSpeedActor@dance@sequence@@` | `0x482e38` | `0x483b38` | `0x449488` |
| `.?AVCoverActor@dance@sequence@@` | `0x483580` | `0x484280` | `0x449bc0` |
| `.?AVBreakTimeSequence@dance@sequence@@` | `0x482a30` | `0x483730` | `0x449310` |
| `.?AVTalentMeasurementSequence@dance@sequence@@` | `0x4830c8` | `0x483dc8` | `0x449718` |
| `.?AVResultSequence@result@sequence@@` | `0x4863e8` | `0x4870e8` | `0x44c5b8` |
| `.?AVWindowActor@result@sequence@@` | `0x4869d0` | `0x4876d0` | `0x44caa0` |
| `.?AVTabComponent@result@sequence@@` | `0x48b480` | `0x48c180` | `0x450f00` |
| `.?AVTabHeader@result@sequence@@` | `0x486a08` | `0x487708` | `0x44cad8` |
| `.?AVGraphTab@result@sequence@@` | `0x48cb28` | `0x48d828` | `0x4525a8` |
| `.?AVLeagueTab@result@sequence@@` | `0x48d600` | `0x48e300` | `0x453080` |
| `.?AVMeasurementTab@result@sequence@@` | `0x48d700` | `0x48e400` | `0x453180` |
| `.?AVRankupWindow@result@sequence@@` | `0x489d10` | `0x48aa10` | `0x44f7b0` |
| `.?AVExtraSaviorWindow@result@sequence@@` | `0x487b28` | `0x488828` | `0x44dc48` |
| `.?AVGalaxyBraveWindow@result@sequence@@` | `0x489520` | `0x48a220` | `0x44f640` |
| `.?AVGradeMedalWindow@result@sequence@@` | `0x489890` | `0x48a590` | **absent** |
| `.?AVSkillWindow@result@sequence@@` | `0x48acc8` | `0x48b9c8` | `0x450748` |
| `.?AVUnlockWindow@result@sequence@@` | `0x48b2b0` | `0x48bfb0` | `0x450d30` |
| `.?AVTotalResultSequence@result@sequence@@` | `0x486e50` | `0x487b50` | `0x44cf20` |
| `.?AVGameOverSequence@sequence@@` | `0x4859d8` | `0x4866d8` | `0x44bf78` |
| `.?AVTimerActor@common@sequence@@` | `0x480558` | `0x481258` | `0x447658` |

**Layout and string anchors:**
- Present in all three builds: `keyboard_usr/key%s_usr`, `body_epass_pin`, `pincode_usr`,
  `body_epass_area`, `select_mode_root`, `mode_main`, `battle_duo`,
  `se_result_eamusement_send`, `dummy_tab_usr`, `tab_%dp_usr`, `payment_window_root`,
  `lang_root`, `se_result_window_switch`.
- The same address in 20260915 and 20261124, e.g. `body_epass_pin` at `0x364d08`.
- `body_login_options` and `login_button_%s` are **absent in 20250805**.

### 14.2 Functions @20260915

The 20261124 and 20250805 columns are 20-byte prologue matches. A "≈" entry is ambiguous (a
generic prologue with several hits) and must be re-derived by AOB or RTTI. "—" means no
prologue match (the code changed).

| function | RVA @20260915 | @20261124 | @20250805 |
|---|---|---|---|
| `pads_poll` | `0x23820` | `0x229e0` | `0x22f80` |
| `pad_button_update` / `pad_states_commit` / `pads_trg_any` | `0x234d0` / `0x235d0` / `0x23c50` | | |
| `pad_states` global | `0x6f2cf0` | | |
| `input_event_fire_on_key` / `_once` / `_pair` | `0x460f0` / `0x461e0` / `0x50b20` | `0x45100` | `0x44ed0` |
| `Component::world_pos` / `in_view` | `0x467a0` / `0x46a90` | | |
| `GridPanel` ctor / `handleInput` / `onUpdate` / `select` / `find_nearest_valid` | `0x48cb0` / `0x49010` / `0x4bd90` / `0x4bf30` / `0x49850` | `handleInput` `0x48100` | `handleInput` `0x48020` |
| `KeySet::KeySet` (InputEvent ctor) | `0x4cbb0` | ≈ | ≈ |
| `InputEventDispatcher` ctor / `handleInput` / `onUpdate` / `send_key_event` | `0x4cdf0` / `0x4d1a0` / `0x4d1d0` / `0x4e640` | `onUpdate` ≈ `0x4c860` | `onUpdate` `0x5dfe0`? |
| `BreakTimeSequence::step` / `register_input` / close | `0x51ac0` / `0x51c70` / `0x51e40` | `register_input` `0x51260` | — |
| `ControlSpeedActor::onUpdate` | `0x56dc0` | `0x56440` | `0x53040` |
| `TalentMeasurementSequence` step | `0x65d30` | | |
| `CoverActor::onUpdate` | `0x682a0` | `0x67a70` | `0x64480` |
| `EntryableAdaptor::onUpdate` | `0x7f8f0` | `0x7f800` | `0x7bac0` |
| `HowToPlaySequence` step / `TitleSequence::onUpdate` / `AdvertiseSequence::onUpdate` | `0x802f0` / `0x83970` / `0x7e020` | | |
| `CautionSequence::onUpdate` | `0x83fd0` | | |
| `EAmEntryRootSequence` build / step | `0x84f60` / `0x85af0` | | |
| `EAmEntryWindowActor` ctor / `onUpdate` | `0x86580` / `0x88560` | | |
| EAPASS_WAIT (login cards) | `0x89ca0` | `0x89df0` | — (flow differs) |
| new-pass select / transfer / new PIN / guide | `0x8b8d0` / `0x8c320` / `0x8ce70` / `0x8eb60` | | |
| existing-pass PIN / `epass_pin_body_open` / agreement | `0x8ed90` / `0x8fd90` / `0x90160` | ≈ | ≈ |
| credit ready / MODESELECT / GAMEMODE / terminate / conn error | `0x93cf0` / `0x94080` / `0x94d80` / `0x958d0` / `0x96440` | | |
| `states_step_wait_pad` / `eam_popup_window_step` / `league_status_step` | `0x97310` / `0x97410` / `0x980b0` | | |
| `update_take_over` / `update_entry_dancer_name` / `key_name` / region select | `0x9d0d0` / `0x9d8d0` / `0x9f7d0` / `0x9f8d0` | dancer name `0x9da20` | `0x96370` |
| `update_page_arrows` / `update_keyboard_view` | `0xa1000` / `0xa1440` | | |
| `LoginCard` ctor / `select` | `0xa1ae0` / `0xa2130` | | absent |
| `LanguageWindowActor` step / `SetItems` / `lang_select_switch` | `0xa5250` / `0xa5870` / `0xa5cb0` | ≈ | ≈ |
| `MatchingCautionSequence` step | `0xa6a40` | | |
| `PaymentWindowActor` ctor / setup / `onUpdate` / `move_cursor` | `0xa8000` / `0xa82d0` / `0xa8c50` / `0xac7c0` | ≈ | ≈ |
| `PreEntrySequence::onUpdate` | `0xadd60` | | |
| `StylePanel` ctor / `onUpdate` / `select`; `SelectStyleSequence` ctor / init / `onUpdate` | `0xae150` / `0xae7e0` / `0xae920`; `0xae980` / `0xaece0` / `0xb0bf0` | `onUpdate` `0xb09e0` | `0xa8ec0` |
| `register_page_callbacks` / `refresh_current_slot` / `advance_node_if_last` | `0xb0640` / `0xb0a50` / `0xb0b10` | | |
| `player_side_entry_decide` / `_begin` | `0xb2a20` / `0xb2d40` | `0xb2810` | `0xaace0` |
| `GameOverSequence::onUpdate` | `0xb41c0` | — | — |
| `ExtraActor` step | `0xb6680` | | |
| `ResultSequence::onUpdate` | `0xbc160` | `0xbbf10` | — |
| `result_windows_pad_input` / `move_side` / `scroll_side` | `0xbf570` / `0xbf620` / `0xbf710` | `0xbf350` (bytes verified) | `0xb5d20` (bytes verified) |
| `WindowActor` tab-bar build / refresh / `move_index` / `scroll_current` | `0xc3c40` / `0xc5470` / `0xc6270` / `0xc6310` | `move_index` `0xc6010` | `0xbc3f0` |
| `TotalResultSequence::onUpdate` | `0xca1d0` | | |
| result window `handleInput`s | `0xd0590`, `0xd5500`, `0xd75e0`, `0xd8e10`, `0xdadc0`, `0xdccc0`, `0xde830`, `0xe09b0`, `0xe1850`, `0xe2b60`, `0xe4900`, `0xe9580` | | |
| `GraphTab::onUpdate` | `0xee2b0` | | |

**arkmdxbio2 @20260915:**
- `fn_406b0` (touch-button sprites) `0x406b0`
- `fn_43fd0` (touch sensor → index) `0x43fd0`
- `ArkTestModePage::virtual_45` (TenKey page) `0x524a0`
- `ArkTestModeInstance::fn_f7e0` (button positions)
- `virtual_14` (menu hints)
- `CalibrationTouch` ctor `0xba4f0`

### 14.3 Data offsets used above (@20260915; re-derive per build)

| object | offset | field |
|---|---|---|
| `EAmEntryWindowActor` | `+0x110` | player |
| | `+0x1a8` | login-card `GridPanel` (shared_ptr) |
| | `+0x1b8` | `login_choice` |
| | `+0x1bc` | `choice` |
| | `+0x1c4` | pin ×2 |
| | `+0x1d4` | pin digit count |
| | `+0x1ec` | name |
| | `+0x1f8` | `nameLen` |
| | `+0x1fc` | keyboard cursor |
| | `+0x200` / `+0x204` / `+0x208` | region index / row / page |
| | `+0x210` | region codes |
| `SelectStyleSequence` | `+0x68` / `+0x70` | payment windows |
| | `+0xf8` | IED |
| | `+0x228` | root grid |
| | `+0x238` / `+0x240` | rows |
| | `+0x248` | SideEntry (`+4` mode, `+0xc` started[2], `+0x3c` side) |
| | `+0x288` | `battle_flag` |
| `PaymentWindowActor` | `+0xa0` | player |
| | `+0xa8` | types |
| | `+0xc8` | cursor (−1 = return) |
| `LanguageWindowActor` | `+0xc0` | sel |
| `ResultSequence` | `+0x498` | `window_actors[2]` |
| | `+0x1a8` | timer window |
| `result::WindowActor` | `+0x58` | side |
| | `+0x78` | tab panel |
| | `+0x88` | tabs |
| | `+0xc8` | `tab_index` |
| | `+0xd0` | kinds |
| | `+0x69` | `needs_refresh` |
| `GridPanel` | `+0x168` | `cur_index` |
| | `+0x170` | dirty |
| `Component` | `+0x60` | parent |
| | `+0x68` | children |
| | `+0x88` | rel x/y (doubles) |
| | `+0xa0` | w/h |
| | `+0xb8` | enabled |

---

## 15. Open questions

1. **Live geometry capture** for the actor-poll screens:
   - entry bodies per side: login options, PIN, name keyboard keys, region cells, agreement
     buttons
   - payment window items
   - language items
   - result `window_%dp_usr` / `tab_%dp_usr` / tab headers

   Do this by reading named clip positions with the libafp exports on a live cabinet, at
   both normal and small-screen (`screen_state_query` 0/1) layouts.
2. **Component-tree rect fidelity on mode select and login cards.** Do the GridPanel-laid-out
   `+0x88/+0xa0` rects coincide with the drawn clips, including on small-screen layouts?
3. **GridPanel "select index i" helper.** Confirm that `update_selection` (ItemLayout) does
   deselect-old / select-new, so that C can jump focus without B walks.
4. **Ark test-menu touch device (D).** What does `ArkIoManager::getTouchPanel()` (+0x228)
   return on MDX — a no-IO stub? Is `fn_43fd0` / `isTouched` reached on MDX? Do the
   `button*` sprites exist in the MDX resources?
5. **20250805 EAPASS_WAIT and result windows.** That build lacks `LoginCard` and
   `GradeMedalWindow`, and `ResultSequence::onUpdate` / `GameOverSequence::onUpdate` /
   `BreakTimeSequence::register_input` have no prologue match there or on 20261124. The input
   semantics probably match; AOBs must be built per function.
6. **IED long-press threshold** (`PadHoldState`, 500 ms per the 20260721 note) and whether a
   synthesized START press+release within one or two polls registers as a plain press on
   BreakTime. Needs live testing.
7. **TalentMeasurement `0x103d`** and **HowToPlay `0x103c`** handlers: confirm they are skips.
8. **Payment item type table** (types 0/1/2/6/7/other → `payment_mode`): map each type to its
   on-screen label before any touch-confirm UX, because real money is involved.
