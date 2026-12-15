# F — Touch coverage sweep (every input-taking screen of DDR World)

Research agent F, 2026-12-15. This is the completeness check for `touch-controls`. It maps
every screen, window, popup and interactive state that reads player input to the approved
plan (design R20–R35 v1, R50–R59 v2, R60–R68 v3, **Amendment 4 R70–R75**), rates how
comfortable each one is to use, and lists the gaps.

Sources:
- the decomp of `gamemdx` 20260915 (`decomp:src/gamemdx/...`) and `decomp:src/arkmdx/units/...`
- Ghidra, read-only, on `gamemdx_20260915.dll`, `gamemdx_20261124.dll`,
  `gamemdx_20250805_STOCK.dll` and `arkmdxbio2_20260915.dll`
- the modpack: `.agents/planning/2026-12-14-touchscreen-native/` (design incl. Amendment 4,
  plan, progress), `docs/ddr_world_scene_ids.md`, the earlier notes `B_song_select.md` and
  `C_other_screens.md` in this directory, and `src/mods/**` / `src/services/**`

Conventions:
- RVAs are file-relative to `0x180000000` and **@20260915** unless tagged otherwise.
- Scene ids are canonical.
- Pad bits are the `pad_states` bits (C §1.1): 0 START, 1/2 LEFT/RIGHT, 3/4 UP/DOWN, 9–18 ten-key
  0–9, 19 "00", 21–25 gameplay mirrors, 26 coin, 27 credit-gated START, 28 card on reader.
  "IED" = `sequence::InputEventDispatcher` logical keys (0 START, 1 L, 2 R, 3 U, 4 D,
  9 + k = ten-key k; `0x10` = ten-key 7 = back; `0x40` = long START).
- **VERIFIED** = read in the decomp and/or Ghidra. **INFERENCE** = reasoned, still to be
  confirmed live.
- Amendment 4 features (R70 touch pad overlay with INSERT CARD, R71 both upper corners,
  R72 instant name typing, R73 instant region focus, R74 payment, R75) count as **planned
  coverage** below. Their decomp checks are in §4.

---

## 0. Summary

- **Input sources (VERIFIED, Ghidra xrefs to `pad_states` `0x6f2cf0` @20260915).**
  - 113 references in 62 functions. Every one is in the lists below or is infrastructure:
    `pads_poll`, commit/clear, lamp and light drivers, `UserFootPanel`, the IED
    hold-timer `0x21fc0`, the `now` clock readers in gameplay, create/delete.
  - The tables in C plus this file account for every reader.
  - New readers that C did not list:
    - `result_score_count_up` `0xbf3a0`: per-side START skips the score count-up.
    - `TalentMeasurementResultActor::onUpdate` `0xc8440`: per-side START.
    - `TimerActor` `0x3c840`: only `reset_track` (coin), which is not player input.
    - `update_sub_window_paseli_result` `0x96b30`.
- **IED owners (VERIFIED, the callers of the IED ctor `0x4cdf0`).** Exactly three:
  - the song-select View (`0x10b2e0`)
  - mode select (`0xb2eb0`)
  - dan break time (`0x50dc0`)

  The design's A.1 statement holds.
- **Other component-key consumers (VERIFIED, callers of `input_event_fire_on_key`
  `0x460f0` / `_pair` `0x50b20`).** The plan's v1/v2 classes, plus classes no controller
  handles:
  - `GalaxyBraveCard` `0x14dd10`
  - `GradePanel` `0x1532a0`
  - `GradePreparePanel` `0x154500` (dan entrance)
  - `RivalPanel` `0x19dce0` (side panel; ten-key 0 cycles the rival)
  - `SidePanel` `0x1a2370` (ten-key 1 cycles the side item, ten-key 4 toggles the numeric
    window)
- **DirectInput (VERIFIED).** `me::hid::impl::di8` builds Keyboard and Pad devices only (no
  mouse). Its users are the engine's input-slot layer, not any player screen. The design's
  "no pointer input" claim stands.
- **Counts.**
  - Inventory: **97 rows** in §1.
    - Ratings: 54 **good**, 14 **awkward**, 12 **missing**, and 17 rows with no player
      input ("—").
  - Gaps: 2 P0 (both conditional on how the cabinet is set up), 12 P1, 11 P2.

---

## 1. Inventory

Column notes:
- **Input**: `poll` = the actor reads `pad_states` itself; `IED` = framework keys; `ark` =
  ark-internal.
- **Plan**: the requirement id that covers the row; "none" = not covered.
- **Comfort**: good, awkward (works, but needs several actions or a hidden route) or
  missing (no touch route).

### 1.1 Boot, attract, title, operator

| canon | Screen / sub-state | Owner @20260915 | Input | Plan | Comfort | Note |
|---|---|---|---|---|---|---|
| 0, 2–6 | Loaders / black | `ResetSequence`, `LoadingSequence`, `LoadCommonEventSequence` | none | — | — | VERIFIED no reader |
| 1 | Hardware / network checks, ark error screens | ark (`MainError`, `ArkErrorMode`) | ark (TEST / SERVICE) | none | missing | INFERENCE: informational; errors are cleared through the operator menu |
| any (ark mode 6) | **Operator / test menu** | ark `ArkTestModeInstance` / `ArkTestModePage` | ark: P1 U/D/L/R/START + TEST/SERVICE | R68 | awkward | Entering needs a physical TEST button (no injection seam exists); §3 G-P0-1 / G-P1-9 |
| any (ark mode 6) | Operator TenKey page | ark `ArkTestModePage::virtual_45` `0x524a0` | ark cursor (touch-panel branch unused on MDX, C) | R68 (cursor) | awkward | |
| 7–13 | Warning, logos, licenses, 20th logo | `EntryableAdaptor::onUpdate` `0x7f8f0` | poll: trg 27 (START + credit), hold 28 (card), entry bit 26 (coin → title) | R20 + R70 card | good | Credit-gated (G-P0-1) |
| 14 | Title | `Entryable<TitleSequence,0>` (same step) | poll trg 27, hold 28 | R20 + R70 | good | "Insert coin(s)" with credit 0: START does nothing (progress log) |
| 15 / 16 / 37 | Attract how-to-play / demo / advertise | `EntryableAdaptor` | as 7–13 | R20 + R70 | good | |
| 41, 18 | Start → language / language → entry loaders | `LoadingSequence` | none | — | — | |
| 42 | Language select | `LanguageWindowActor` `0xa5250` (in `PreEntrySequence` `0xadd60`) | poll, either pad: U/D/L/R → `lang_select_switch` `0xa5cb0`, START | R56 | good | Timer idle cancels |
| — | QC mode | `demo::QcModeActor` `0x82540` | none (ark QC bank) | — | — | VERIFIED no reader |

### 1.2 e-amusement entry, scene 19 (two `EAmEntryWindowActor`s, one per side)

`EAmEntryWindowActor::onUpdate` `0x88560` indexes a 68-entry step table by the ark
entry-flow scene (VERIFIED: `decomp:src/gamemdx/Game/Sequence/Entry/league_status_build.cpp`).
Each step polls only its own player's pad. In this table "sN" is the ark entry-flow scene
and "st" is the window's step state.

| ark s | Sub-state | Fn | Input (own pad) | Plan | Comfort | Note |
|---|---|---|---|---|---|---|
| any (st 0/0x3c) | Card scan anywhere | `0x88560` | hold 28 | R70 INSERT CARD | good | Needs a configured uid |
| 0 | NOENTRY: waiting window for a side that has not entered | `0x896c0` | trg START (decide for a button entry) | none (R66 lists no NOENTRY) | missing | VERIFIED st 1: `pads[p].trg.on(0)` hands the scene back |
| 1 st 1 | Login options: 3 `LoginCard`s (guest / cardless / reader) | `0x89ca0` | L/R → grid `onInput`, START, hold 28 | R61 + R70 | good | |
| 1 st 7–8 | "Touch your e-pass on the reader" prompt (`body_epass_check`) | `0x89ca0` | hold 28 = auth; **DOWN (trg 4) = cancel**; timeout | R70 (card) | awkward | No cancel by touch: START does nothing here |
| 1 st 9–11 | Cardless 2D-code wait | `0x89ca0` | **DOWN = cancel**; timeout | none | missing | Needs a phone; cancel is the only action |
| 1 @20250805 | Older login prompt, no cards | `0x85fa0` @20250805 | trg START = **play as guest**; hold 28 = card; timeout | R61 says "ignore touch" | missing | VERIFIED Ghidra: `+0x934 & 1` → `se_common_decide_a`, scene handed back as guest |
| 2, 3, 7, 8, 11–13 | Connect / check clip steps | `clip_in_step`, `clip_in_out_step` | none | — | — | |
| 4 | New pass: sign up vs transfer | `0x8b8d0` | L/R, START after 1 s | R62 | good | |
| 5 | Transfer info (2D code + card no.) | `0x8c320` | START after 4 s | R66 | good | |
| 6 | New PIN ×2 | `0x8ce70` | trg bits 9–18; START shows card no.; cancel `rep 0 && trg 2`; timeout | R70 pad + R63 keys | good | Cancel timing: §4.3 |
| 9 | Entry guide | `0x8eb60` | START | R66 | good | |
| 10 | Existing-pass PIN | `0x8ed90` | digits, LEFT clears, START shows card no., cancel `rep 0 && trg 2` | R70 + R63 | good | §4.3 |
| 14 | Agreement YES/NO | `0x90160` | L = yes, R = no, START only once a choice shows (`btn_yes_no_usr` frame ≥ "yes") | R62 | good | |
| 15–17 | Save / load / guest create | network | none | — | — | |
| 18 | Credit ready / profile window | `0x93cf0` | START or timeout | R66 | good | |
| 19 / 20, 48–50 | PASELI check / results | `0x96820` / `0x96b30` | START / timeout | R66 | good | |
| 21 / 22 | MODESELECT: league window, e-amusement popups `0x97410`, league status `0x980b0`, wait `0x97310` | `0x94080` | START (or 10 s) | R66 | good | |
| 27 | GAMEMODE: save result, guide | `0x94d80` | START after 0.5 s / 2 s, or auto | R66 | good | |
| 39–41 | e-pass terminate guides | `0x958d0` | START / timeout | R66 | good | |
| 42–47, 54, 58, 59, 67 | Connection / ID errors | `0x96440` | START / timeout / 5 s | R66 | good | |
| 60 / 61 | Title / close | `0x9ca50` / `0x9ceb0` | none | — | — | |
| 62 | Takeover complete | `0x9d0d0` | START | R66 | good | |
| 63 st 0xe–0xf | Dancer-name caution (`dnc_caution_usr`, 5 s) | `0x9d8d0` | START only plays the error SE | none | — (wait) | |
| 63 st 0x10 | Dancer-name **confirm** window | `0x9d8d0` | START | none (R72 covers keys only) | missing | Also times out |
| 63 st 0x13 | Dancer-name keyboard (10×5, `keyboard_usr/keyNN_usr`) | `0x9d8d0` | rep L/R/U/D (L-held + rep R = down), START types | R72 | good | §4.1 (no standalone typing routine) |
| 63 st 0x14 | Taboo check / error | `0x9d8d0` | none (network) | — | — | |
| 64 | Region (3×5 per page + page arrows) | `0x9f8d0` | rep U/D/L/R, START = take region or turn page; timeout takes the current one | R73 | good | §4.2 |

### 1.3 Mode select and payment, scene 20

| Sub-state | Owner | Input | Plan | Comfort | Note |
|---|---|---|---|---|---|
| Mode panels (solo / duo) | `SelectStyleSequence` IED + `StylePanel` grids | IED L/R paged; START polled by `player_side_entry_decide` `0xb2a20` | R55 | good | |
| Battle row | same | same, shown only when pairing allows | R55 | good | |
| Payment list (per side) | `PaymentWindowActor::onUpdate` `0xa8c50` st 3 | rep U/L up, D/R down (`0xac7c0`), START buys / chooses / return | R67 / R74 | good | |
| Payment receipt / balance (st 5 → 7) | same | START closes (or idle) | none | awkward | VERIFIED st 7: `!idle && !trg.on(0)` waits |
| Timer | `TimerActor` | none | — | — | |

### 1.4 Pre-song band

| canon | Screen | Owner | Input | Plan | Comfort |
|---|---|---|---|---|---|
| 21 | Caution | `CautionSequence` `0x83fd0` | none | — | — |
| 22, 24 | Loaders | — | none | — | — |
| 23 | In-flow how-to-play | `HowToPlaySequence` `0x802f0` | START after 5 s, either pad | R20 | good |
| 26, 27 | Song decided / stage indicator | `SelectMusicTerminateSequence`, `LoadingSequence` | none | — | — |

### 1.5 Song select (25, 47, 49: `SelectMusicSequence` → View)

| Element | Owner @20260915 | Input | Plan | Comfort | Note |
|---|---|---|---|---|---|
| Wheel music cards | `MusicPanel` / `GridPanel` / `MusicCard` | IED U/D/L/R, START | R21–R24, R54 | good | |
| Back / Filter / Sort / Menu / Random / Skip / Empty cards | header and function cards | START | R21, R52 | good | |
| **Galaxy Brave card** (GB folder: `GalaxyBraveHeader` + `GalaxyBraveCard`s, 402-wide rows) | `GalaxyBraveCard::handleInput` `0x14dd10`, `select` `0x14f300` | START = open the trial (`toggle_trial`); in a trial: L/R move the icon panel (`+0x150`) and re-set the song, START decides (event 12), key 0x10 (ten-key 7) closes | none (not in `is_wheel_item`) | missing | VERIFIED |
| GB trial icons | `GalaxyBraveIcon` (select `0x14ae50` only moves the icon + SE) | via the card's L/R | none | missing | A grid select on `+0x150` would skip `set_current_song` / `store_icon_values` / `apply_selected_brave` (they run in the card's L/R handler) |
| **Dan course list** (Grade folder: one `GradePanel` holding a GridPanel of `GradeCard` "dan01..16") | `GradePanel::handleInput` `0x1532a0` | U/D (`grade_panel_step_*` + `refresh_dan_list("up"/"down")`), START decide | none | missing | Absent on 20250805 / 20260224. A grid select would skip `refresh_dan_list` |
| **Dan entrance** (replaces DifficultyPanel in the dan folder) | `GradePreparePanel` `0x154500`, OnStart `0x1553b0` | GridPanel of 3 `VirtualButton`s: challenge (`dan_entrance_close`), back (event 8, enabled while time allows), option (event 0x12); START on the current one | none (R25 assumes DifficultyPanel) | missing | Visuals `dan_entrance_precomp_usr/button_{challenge,back,option}` (strings ×20261124; absent 20250805) |
| Extra Savior folder | `ExtraSaviorListGenerator` (MusicCards) + `ExtraSaviorHeader` | as the wheel | R21 | good | INFERENCE: the header is display-only |
| Folder window cards + carousel | `FolderPanel` / `FolderCard` `0x13ff30` | L/R, START | R27, R54 | good | |
| Folder confirm frame (Challenge! / Cancel) | `FolderFrame` `0x13ec70` | L/R choose, START | R27 (any tap = START, swipe = L/R) | awkward | No per-button tap; a tap confirms whatever is focused |
| Difficulty slots (per side) | `DifficultyPanel` `0x1147d0` | U/D, L/R row switch, START | R25 (+ D34) | good | |
| Difficulty option row ("options" / "back", `option%dp_usr/item%d_usr`) | same (row `i1a8 = 1`, `move_cursor` `0x1150f0`) | L/R to the row, U/D, START | none | awkward | Reachable as pinpad 9 / 7 through the legend or R70 |
| Side panel item cycle / numeric window | `SidePanel` `0x1a2370` | ten-key 1 (0xa), ten-key 4 (0xd) | R26 (legend) / R70 | awkward | The legend is visible only when the side item **is** the ten-key item (progress: only after pressing ten-key 1 twice) |
| Ten-key legend | `TenkeyPanel` | — (tap = pinpad k) | R26 | good when shown | |
| Rival side item | `RivalPanel` `0x19dce0` | ten-key 0 (code 9) cycles the rival | none | awkward | Pinpad 0 is reachable only through R70 (the legend's 0 is blank) |
| Record / closed side items, info panel, guide frame, scroll bar | display | none | — | — | |
| Options overlay | `OptionPanel` / `OptionForm` | IED | R50 | good | |
| Filter overlay | `FilterPanel` `0x136050` | IED | R51 | good | |
| Sort step | ten-key 3 / Sort card | — | R52 | good | |
| Stage-skip overlay | `StageSkipPanel` | IED | R53 | good | |
| Chords: UP+DOWN = back, LEFT+RIGHT = filter, long START = options | View `0x10efa0` | IED | R28 / R11a, R51 / legend, R24 | good | |
| Single / double (ten-key 8), wheel difficulty (ten-key 2 / 5) | View | IED | R26 / R70; R25 in the window | good | |
| Timer | `TimerActor` | none (auto-decides at 0) | — | — | |

### 1.6 Gameplay and its neighbours

| canon | Screen / element | Owner | Input | Plan | Comfort | Note |
|---|---|---|---|---|---|---|
| 28 | Hi-speed change | `ControlSpeedActor` `0x56dc0` | trg 21 / 22 (menu R/L mirrors), if the option allows | none (R30 drops other touches) | missing | Stock feature |
| 28 | Lane cover toggle / move | `CoverActor` `0x682a0` | trg 23 (START), rep 24 / 25 | none | missing | Stock feature |
| 28 | Quick Restart / Quick Fail (mod) | `quick_restart_or_fail` | pinpad 1 / 3 | R30 swipes | good | |
| 28 | Training scrub RW / FF (mod) | `training_mode` | pinpad 7 / 9 | R30 double-taps | good | |
| 28 | Training A / B / restore markers (mod) | `training_mode` | pinpad 4 / 6 / 5 | none (R70 excludes gameplay) | missing | |
| 52 | Matching gameplay | `MatchingDancePlaySequence` `0x624d0` | same actors (+ `now`) | none (gameplay gate is 28) | — | Fine: online |
| 40 | Dan break time | `BreakTimeSequence` IED `0x51c70` | START (on release) continues; long START toggles options; UP+DOWN **or ten-key 7** (key 0x10) closes the panel; option rows | R58 + R50 | good* | *§4.4 conflict |
| 44 | Talent measurement intro | `0x65d30` | per-side START after 5 s | R20 | good | |

### 1.7 Results, logout, matching

| canon | Sub-state | Owner | Input | Plan | Comfort | Note |
|---|---|---|---|---|---|---|
| 30 / 54 | Score count-up | `result_score_count_up` `0xbf3a0` | per-side START jumps to the score | R20 (one side) / none (versus) | awkward | Not named in R57 |
| 30 / 54 | Window queue (Rankup, Unlock, SkillUnlock, GradeUnlock, GradeMedal, Skill, GalaxyBrave ×5, ExtraSavior) | state 18 → window `handleInput`s | per-side START fast-forwards | R57 | good | |
| 30 / 54 | Talent-measurement result | `TalentMeasurementResultActor` `0xc8440` | per-side START (> 0.1 s) | R57 window phase (implicit) | awkward | INFERENCE: phase derivation must include it |
| 30 / 54 | Tabs | `result_windows_pad_input` `0xbf570`, `WindowActor` | L/R tab, U/D scroll, START (either) closes | R57 | good | |
| 30 / 54 | e-amusement "send now" | `WindowActor` refresh `0xc5470` | ten-key 1 per side | R70 pad | awkward | `eamu_%dp_usr` is drawn but not tappable |
| 30 / 54 | Graph-type cycle (platinum) | `GraphTab` `0xee2b0` | ten-key 5 | R70 pad | awkward | |
| 30 | Extra-stage stars | `ExtraActor` `0xb6680` | START skips | R20 (one side) / none | awkward | |
| 30 | States 29 / 33 (closing, extra shutter) | `0xbc160` | START either / 3 s | R20 / R57 closing | good | |
| 31, 33, 36, 38, 53, 55, 57 | Loaders / waits | — | none | — | — | |
| 32 / 56 | Final results (+ `SkillWindow` per side) | `TotalResultSequence` `0xca1d0` | START either; per-side skill fast-forward | R20 | good | |
| 34 | e-amusement logout ("game over — Enter") | `EAmExitRootSequence` | START (live-verified) | R20 | good | |
| 35 | Thank you | `GameOverSequence` `0xb41c0` | START either, or 10 s | R20 | good | |
| 45 / 58 | Matching caution / no-match banner | `0xa6a40` | START either | R20 | good | |

### 1.8 Modpack surfaces

| Surface | Input today | Plan | Comfort | Note |
|---|---|---|---|---|
| Mod menu | ten-key 0-0-0, ten-key 1 / 3, menu buttons | R33–R35, R71 | good | |
| SMX overlay (menu, pinpad, card) | its own touch consumer | R36 | good | The maintainer wants to retire it (§2) |
| Per-player option rows (`custom_options`: training, bot opponent, DDR SELECTION, WebUI options, timer freeze, premium free, …) | options overlay | R50 | good | |
| StepMania folders | folder window | R27 | good | |
| Quick logout (ten-key 9 ×3 at song select) | pinpad | R70 pad (×3) | awkward | Each press also toggles the options overlay natively |
| Classic difficulty (pad double-tap) | stage panels | — (feet) | good | |
| 2-Player BPL HUD, multiplayer bot | none (HUD / phantom side) | R14 bot exclusion | good | |
| Toasts, training timeline HUD | display | — | — | |

---

## 2. Touch-only playability (no buttons, pinpad or card reader)

What a full session needs, in order, and what covers each step once v1–v3 and Amendment 4
are built:

| Moment | Covered by | Depends on the SMX overlay today? | Remaining issue |
|---|---|---|---|
| Credit (coin mode) | **nothing** | no (the SMX overlay has no coin button either) | G-P0-1 |
| Free play | operator menu setting | no | Changing it needs TEST (G-P0-1) |
| Press START (attract, title) | R20 | yes until v1 shipped; R20 now | — |
| Insert card | R70 INSERT CARD (uid from `touch_controls.p1card/p2card`, else `smx_hardware.*`) | yes today | Without a uid: guest only (fine) |
| Language | R56 (v2) | yes today | — |
| Guest / e-pass choice | R61 (≥ 20260224), **20250805: gap** | yes | G-P1-3 |
| PIN | R70 pad (+ R63 CLEAR / CANCEL) | yes | Cancel timing §4.3 |
| New account (agreement, name, region) | R62, R72, R73 | yes | Name confirm window (G-P1-4) |
| Popups, saves, errors | R66 | yes | Reader / 2D-code cancel (G-P1-2), NOENTRY (G-P1-5) |
| Mode select, payment | R55, R74 | yes | Receipt window (G-P2-1) |
| Song select | R21–R29, R50–R54 | partly | Galaxy Brave, Grade/dan (G-P1-6/7), back on single-touch frames (G-P1-8) |
| Gameplay | feet; R30 gestures | no | Training markers (G-P1-10); hi-speed / cover (G-P2-6) |
| Break time | R58 | yes | §4.4 |
| Results / final / logout / game over | R20, R57 | partly | Versus count-up / extra phases (G-P1-11) |
| End session early | quick logout via R70 (9 ×3) | yes | G-P2-7 |
| Test / service | **nothing** | no | G-P0-1, G-P1-9 |
| Versus on one screen | R14 (one primary contact per half), per-side windows and pads | — | Needs a multi-contact digitizer for simultaneous play; a single-contact frame still works turn by turn |
| Doubles | the one entered side; R14 | — | — |

**Retiring the SMX overlay (maintainer goal).** R70 replaces the overlay's pinpad and INSERT
CARD. R20–R74 replace its menu diamonds screen by screen. Nothing on the SMX overlay is
missing from the plan, except one thing: the diamonds give "any menu button on any screen",
which is the universal fallback when a controller's derivation misses.

Proposal (P2, G-P2-11): an optional **menu-arrow cluster** in R70's pad overlay (U/D/L/R/START
per side, the SMX diamonds' function) so the overlay is a strict superset of the SMX one.

---

## 3. Gap list (prioritized)

The "route" column uses these actuation types:
- **pulse**: button pulse (`request_menu_pulse` / `_steps`)
- **pin**: `request_pinpad_pulse`
- **grid**: `GridSelect` → `find_nearest_valid`
- **ckey**: `ComponentKey` (`send_key_event` `0x4e640`)
- **sem**: a semantic routine

### P0 — blocks a touch-only session (both conditional on how the cabinet is set up)

| id | Screen | Problem | Proposal | Route / derivation | Effort | Plan step |
|---|---|---|---|---|---|---|
| G-P0-1 | Title / attract, in coin mode, and the operator menu | No touch path to a **coin**, a **service credit** or **TEST**. A coin-mode install with no buttons cannot start a game, and cannot reach the operator menu to switch to free play. R68's widgets also need a physical TEST press first. | Operator-only mod-menu GLOBAL SETTINGS action rows "Insert coin", "Service credit" and "Open test menu" (the menu is already touch-reachable; no gesture can be hit by accident), hidden unless the operator-only key `touch_controls.operator_actions` is set | New `input_manager` seams on the ark IO exports `arkGetIOCoinTrigger`, `arkGetIOServiceTrigger`, `arkMDXGetTestButton` (resolved by name in arkmdxbio2; INFERENCE: they are IO-singleton vtable reads like the 10-key that `request_pinpad_injection` already detours) | M | New step (operator utilities) |
| G-P0-2 | Any controller whose derivation misses on a build | The fallback is "inert". With the SMX overlay retired, a touch user then has **no** way to press the missing button on that screen. | R70 pad gains an optional U/D/L/R/START cluster per side (= G-P2-11, raised to P0 only once the SMX overlay is retired) | pulse | S | Step 19 / R70 step |

### P1 — awkward or uncomfortable

| id | Screen | Problem | Proposal | Route / derivation | Effort | Plan step |
|---|---|---|---|---|---|---|
| G-P1-1 | §4.4 break time | R58 "tap outside = START" collides with R50 "outside = back" while the option panel is open | Panel open: outside = pinpad 7 (key 0x10 closes the panel, VERIFIED). Panel closed: outside = START. | pin / pulse | S | Step 12 |
| G-P1-2 | Entry s1 st 7–8 (reader prompt), st 9–11 (2D code) | Cancel is DOWN; R66 sends START, which does nothing | Own-half tap = nothing. Two-finger tap / right-click / a mod CANCEL widget = DOWN. R70 INSERT CARD for st 8. | pulse DOWN; step from `EntryStep` + `step_state` (+0x88 stack) | S | Step 18 |
| G-P1-3 | Entry s1 @20250805 (and 20260224 if alike) | R61 ignores touch; the decomp shows START = play as guest | Own-half tap = START (guest), R66 rate limit | pulse; per-family step dispatch (prologue differs, C §14.2) | S | Step 18 |
| G-P1-4 | Dancer name st 0x10 confirm, st 0xe/0xf caution | R72 covers keys only | Confirm: own-half tap outside the keyboard (or tap the `confirm_usr` clip) = START. Caution: ignore (5 s wait). | pulse; `step_state` derived from `0x9d8d0` | S | Step 20 |
| G-P1-5 | Entry s0 NOENTRY | No touch for the decide START on the not-entered window | Own-half tap = START (R66 rules) | pulse | S | Step 18 |
| G-P1-6 | Song select, Galaxy Brave folder | GB cards and trial icons are not tappable | Add `GalaxyBraveCard` to the wheel classes (tap = grid select, tap again = START = open trial). Open trial: tap an icon = L/R steps by Δ (never a grid select, see §1.5); tap the current icon / card = START; two-finger tap / right-click / pin 7 = close. | grid + pulse steps; RTTI `GalaxyBraveCard` / `GalaxyBraveIcon` (present ×3) | M | New step (special folders) |
| G-P1-7 | Song select, Grade folder + dan entrance | The dan course list and the dan-entrance buttons are not tappable; R25 assumes `DifficultyPanel` | `GradeCard` tap = U/D steps by Δ inside `GradePanel` (keeps `refresh_dan_list`), tap the current card = START. Entrance: tap challenge / back / option (clips `dan_entrance_precomp_usr/button_*`) = grid select of the VirtualButton + START (the select callback is only the hover label). | pulse / grid + ckey; RTTI `GradePanel`, `GradeCard`, `GradePreparePanel` (absent 20250805 / 20260224) | M | New step (special folders) |
| G-P1-8 | Song select back with no Back card (GB / Grade folders) on single-contact frames | Back needs a two-finger tap or right-click; IR / mouse-mode frames have neither | A mod BACK widget (top of the wheel column) while the wheel has no `FolderHeaderCard` | pin 7 | S | New step (special folders) |
| G-P1-9 | Operator menu detection | R68's fallback is "after a TEST press seen in scene 1". Test mode can open in any scene. | Detect with `arkGetCurrentMode() == 6` (export by name; INFERENCE that 6 = test mode: EntryableAdaptor stops entries and the game mutes SEs in mode 6) | ark export | S | Step 22 |
| G-P1-10 | Gameplay, training markers | Pinpad 4 / 5 / 6 are unreachable (R70 excludes gameplay) | While `training-mode` is enabled: a minimal 3-key training pad (A / RESET / B) shown by the same corner hold during gameplay, or long-press halves (left = A, right = B; two-finger tap = restore) | pin 4 / 5 / 6 | S | New step (gameplay extras) |
| G-P1-11 | Results, versus | The count-up skip, the extra-stars skip and the talent-measurement result are per-side START phases that R57 does not name | Extend the R57 phase map: count-up / talent-measurement / extra = own-half tap = START for that side | pulse; phase from the `ResultSequence` state (+ count-up per side `+0x1b8 != +0x1b0`) | S | Step 15 |
| G-P1-12 | Song select, difficulty option row; side-panel legend visibility | Options / back items not tappable; the legend is hidden until ten-key 1 is pressed twice | Tap `option%dp_usr/item0` = pin 9, `item1` = pin 7. Tap the side-panel header = pin 1 (cycle to the legend). | pin; AFP clip rects | S | New step (special folders) or Step 13 |

### P2 — nice to have (R75 coverage principle)

| id | Screen | Proposal | Route | Effort | Step |
|---|---|---|---|---|---|
| G-P2-1 | Payment receipt / balance (st 7) | Own-half tap = START | pulse | S | Step 21 |
| G-P2-2 | Folder confirm frame | Per-button tap through the clips (names via the R59 inspector) | pulse L/R + START | S | Special folders |
| G-P2-3 | Rival side item | Tap = pin 0 for that side | pin | S | Special folders |
| G-P2-4 | Results e-amusement send / graph type | Tap `eamu_%dp_usr` = pin 1; tap the graph tab body = pin 5 | pin | S | Step 15 |
| G-P2-5 | Entry PIN: show the card number | Tap the card-number text = START | pulse | S | Step 19 |
| G-P2-6 | Gameplay hi-speed / lane cover | Opt-in: vertical swipe on own lane = cover U/D; two-finger tap = cover toggle | pulse (mirrors 21–25 follow automatically) | S | Gameplay extras |
| G-P2-7 | Quick logout | A mod-menu "END SESSION" action (song select only) calling `quick_logout`'s trigger | ours | S | Operator utilities |
| G-P2-8 | Ark error / hardware-check screens | Covered only via the operator menu | — | — | — |
| G-P2-9 | Song-select scroll bar | Drag the thumb = pixel drag | sem | M | after Step 14 |
| G-P2-10 | Mode select timer, all countdowns | none needed | — | — | — |
| G-P2-11 | R70 pad menu-arrow cluster (SMX parity) | U/D/L/R/START per side | pulse | S | R70 step |

### Proposed new plan steps (after Step 22, per R75)

- **Step 23 — Special song-select folders and side items.** G-P1-6, G-P1-7, G-P1-8,
  G-P1-12, G-P2-2, G-P2-3.
- **Step 24 — Gameplay extras.** G-P1-10 and the opt-in G-P2-6.
- **Step 25 — Operator and session utilities.** G-P0-1, G-P1-9 if it is not done in
  Step 22, G-P2-7.

Fold the rest into existing steps:
- Step 12: G-P1-1
- Step 15: G-P1-11, G-P2-4
- Step 18: G-P1-2, G-P1-3, G-P1-5
- Step 19: G-P2-5
- Step 20: G-P1-4
- Step 21: G-P2-1
- the R70 step: G-P0-2 / G-P2-11

---

## 4. Design checks against the decomp

### 4.1 R72 dancer-name typing (VERIFIED)

1. **There is no standalone typing routine.** `inputName` is force-inlined into
   `update_entry_dancer_name` `0x9d8d0`. Typing happens only on `trg.on(0)` at the current
   cursor (`+0x1fc`): `keyChar(cursor)` 'e' = decide, 'b' = erase, else append; at 8
   characters the cursor jumps to `0x31`.
2. **The relabel is diff-driven inside one call.** `old` is captured at entry; key labels
   change only if the cursor moved during that call.
3. The safe recipe on the game thread between frames is:
   1. Write the cursor.
   2. Relabel exactly as the game does:
      - the old key: `keyboard_usr/key%s_usr` → `loop_off`, bitmap
        `keyboard_usr/key%s_usr/word_off` = `sceawi_name_key_word_<word>`
      - the new key: the same with `loop_on` / `word_on`
      - names come from `key_name` (index + 1 as `%02d`, `_decision`, `_back`) and the
        word table at `0x484550`
      - the exports needed already exist in `bm2d_api` (`mc_op_str`, `mc_load_bitmap`)
   3. Then pulse START.
4. Guards for the recipe:
   - Only in step state `0x13` and while the window is active.
   - The `name_keyboard_chars` skip rule (same char / 'n') decides which cell a multi-cell
     key maps to.
   - The game's own in-call cursor writes (to `0x31` after 8 characters, to `0x2f` after a
     taboo failure) then relabel consistently.
5. Cross-build: the function is the single xref of `keyboard_usr/key%s_usr/word_off`
   (20260915 `0x9d8d0`, 20261124 `0x9da20`, 20250805 `0x96370`). The cursor offset and the
   word table come from its operands.

### 4.2 R73 region focus (VERIFIED)

1. `region_set_visible(RegionView{actor}*, index, code, loop)` is a real function:
   - `0xa0d10` @20260915, `0xa0e60` @20261124, `0x99750` @20250805
   - each is the unique xref of `region%02d_usr/region_%s_usr`
2. Instant focus therefore works:
   1. Write `i200` (`+0x200`).
   2. Call it for the old index with `loop = false` and for the new index with
      `loop = true`. The code is `area_codes[page*15 + i]` (vector `+0x210`).
3. Precondition: `cursor_row` (`+0x204`) must be 0. If it is 1 or 2, an arrow is lit; send UP
   first (the game unlights the arrow), or call `update_page_arrows`.
4. **Paging by swipe:** the game changes page only through START on an arrow row. The
   semantic alternative, `update_keyboard_view` `0xa1440`, takes a stack-built
   `KeyboardView` struct (perPage, actor, RegionView, PageArrows, 1, 2), which is fragile.
   Recommend implementing the swipe as a paced walk to the arrow row (DOWN from the bottom
   row; the game picks the left or right arrow from the column and page), then START, then
   UP.
5. "Tap again = confirm" is START with `cursor_row == 0` (VERIFIED). The window timeout also
   confirms the current region.

### 4.3 R63 / R70 PIN CANCEL timing (VERIFIED)

1. Cancel is `rep.on(0) && trg.on(2)`. RIGHT triggers for a single poll. START's `rep` fires
   on its press edge, at the 20th and 30th poll, then every 2 polls.
2. "START held + RIGHT" therefore only works if RIGHT's edge lands on a START repeat poll.
3. **Press START and RIGHT on the same poll** (both edges coincide), or hold START ≥ 30 polls
   and keep RIGHT's press across two polls.
4. START alone shows the card number and LEFT clears the digits, so a mis-sequenced cancel is
   harmless.
5. The R17 pacer must allow START+RIGHT together (it forbids only opposite directions).

### 4.4 R58 vs R50 in break time (VERIFIED)

1. The break-time option panel is `selectmusic::OptionPanel` (`p78`, so R50 applies).
2. `register_input` `0x51c70` gives the panel's own callbacks precedence. A START while the
   panel is open is consumed by the form (row step / next tab) and does **not** continue.
3. Key `0x10` (UP+DOWN chord **or ten-key 7**) closes the panel. Outside taps while the panel
   is open must be pinpad 7, not START (G-P1-1).

### 4.5 R25 and the R21 class list

- **R25** assumes the mode-2 window is a `DifficultyPanel`. In the dan folder it is a
  `GradePreparePanel`.
- **R21's class list** (`UiClass::is_wheel_item` in `src/services/ui_tree/classes.rs`) lacks
  `GalaxyBraveCard`, `GradePanel` and `GradeCard`. These folders are untouchable today (G-P1-6,
  G-P1-7).

### 4.6 Smaller corrections

- **R61 on 20250805** is wrong: START = guest. The step should be "own-half tap = START"
  (G-P1-3).
- **R66 list.** It misses:
  - NOENTRY START (G-P1-5)
  - the DOWN-cancel states 8 and 11 (G-P1-2)
  - the dancer-name confirm window (G-P1-4)
  - the payment receipt window (G-P2-1)
- **R68.** "Operator menu active" should come from `arkGetCurrentMode` (mode 6, INFERENCE),
  not from a scene-1 TEST press. Test mode can open from any scene, and nothing in the plan
  presses TEST (G-P0-1, G-P1-9).
- **R57.** The phase map needs the count-up, talent-measurement and extra-stars per-side START
  states (G-P1-11).
- **A1 / A.1.** Confirmed:
  - Gameplay reads only the menu mirrors (bits 21–25) and `now`.
  - The ten-key is read only by the IED screens, `result::WindowActor` (ten-key 1) and
    `GraphTab` (ten-key 5).
  - There are three IED owners.

### 4.7 R70 / R71 corner conflicts

1. **The hold must swallow its contact.**
   - On every R20 advance screen, a corner hold followed by its lift must not also deliver a
     Tap (= START).
   - The mod-menu toggle avoids this today because a menu open or close orphans every router
     contact (progress, Step 9 notes). The pad toggle needs the same orphaning, or the gesture
     layer must close a fired contact with Cancel.
   - Check the case where `long_press` is not in the active ShapeSet: per the Step 2 notes the
     contact should end in Cancel, but verify this with a test.
2. **Gameplay exclusion.** Exclude canonical 52 (matching gameplay) as well as 28.
3. **SMX overlap.**
   - The SMX **P2** HIDE OVERLAY button (centre (1205, 35), 120×30) covers most of the new
     upper-right corner (R71), just as P1's does on the left (the documented option A). With
     smx-hardware on, the overlay claims those contacts first.
   - The SMX bottom diamonds stay outside both lower corners at scale 1: P1 Down spans x 65–135
     and P2 Right spans x ≈ 1082–1152. Scaling moves them inward.
   - VERIFIED from `src/mods/smx_hardware/overlay_model.rs`.
4. **Game UI in the corners (INFERENCE, no live geometry).**
   - No interactive game element in the decomp is anchored to a 64×64 screen corner.
   - The operator-menu touch sprites sit at x 80–92 % and y 5–21 %: Up at (1101, 36) and the
     ten-key page from (998, 151). Both fall outside the top-right 64×64.
   - Per-side entry windows (keyboard, region grid) and payment windows are the most likely to
     come near the lower corners. Check them with `debug_outlines` and the R59 inspector during
     Steps 18–21.
5. **Auto-show the pad on PIN steps.** R70 replaces R63's automatic PIN-step pad with a manual
   toggle. For comfort, show the pad automatically for the owning side while that side's PIN
   step is active (s6 / s10), still suppressed while the SMX pinpad is visible. The manual
   toggle stays for every other use. R41 redaction should key on "pad visible", in any scene.
6. **INSERT CARD timing (VERIFIED).** `pads_poll` sets bit 28 only while
   `range_value_or_six() == 5 && mode_ready()`. A card tapped too early (boot, or the
   operator menu) is ignored, which is fine. In entry, the card is read in every step whose
   first stack is at 0 / 0x3c (the attract band and EAPASS_WAIT) and at the reader prompt.
