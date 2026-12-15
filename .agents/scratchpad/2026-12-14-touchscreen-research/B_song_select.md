# B — Song-select screen (`sequence::selectmusic`) for touch-native control

Scope: scene SONG_SELECT, `sequence::selectmusic::SelectMusicSequence` and everything it
builds. Primary build **20260915** (addresses are RVAs, i.e. file-relative to
`0x180000000`, written `0x49850 @20260915`). Sources:

- decomp = `decomp:src/gamemdx/...` (the maintainer's C++ reconstruction of 20260915;
  headers `decomp:src/gamemdx/include/types/sequence/selectmusic/*.h`, code
  `decomp:src/gamemdx/Game/Sequence/SelectMusic/Component/*.cpp`,
  generic framework `decomp:src/gamemdx/Game/Sequence/layout_items.cpp`,
  `.../sequence__InputEventDispatcher.cpp`, `.../sequence__Button.cpp`, `.../Component.cpp`);
- Ghidra read-only checks on `gamemdx_20260915.dll`, `gamemdx_20261124.dll`,
  `gamemdx_20250805_STOCK.dll` (decompile / memory reads / byte searches only);
- prior modpack research: `docs/touchscreen_native_feasibility.md` (20260721),
  `docs/filter_menu_system_research.md`, `docs/filter_scroll_research.md`,
  `docs/random_song_entry_research.md`, `docs/options_scroll_research.md`, module docs of
  `src/services/wheel_cards.rs`, `src/services/selectmusic_highlight.rs`,
  `src/services/options_scroll.rs`, `src/services/custom_options/*`.

Tags: **VERIFIED** = read in decomp and/or confirmed in Ghidra; **INFERENCE** = reasoned,
not proven; **OPEN** = not answered.

---

## 0. Key findings (summary)

1. **The whole screen is a retained 2D component tree with real geometry in 1280×720.**
   Every `sequence::Component` has a local position at `+0x88/+0x90` (doubles, relative to
   the parent at `+0x60`), a **size** at `+0xa0/+0xa8` (doubles), children at `+0x68/+0x70`
   (`vector<Component*>`), an enabled/chain flag at `+0xb8` and an "in view and enabled"
   flag at `+0xb9`. `Component::world_pos` (`0x467a0 @20260915`) sums parents;
   `Component::in_view` (`0x46a90`) tests the rect against a 1280×720 screen grown by 20%.
   `view_size`/`area_size` are **1280.0 × 720.0** (Ghidra memory read). **Note: the decomp
   header names `+0xa0` "pos" but it is the SIZE** (MusicPanel/SortCard/VirtualButton ctors,
   `in_view`, `grid_first_offset`, `docs/filter_menu_system_research.md` §3.1 all agree).
   This is the S2/S4 hit-geometry source for cards, folder cards, filter chips, option rows.
2. **The "wheel" is a `sequence::GridPanel`** (owned at `MusicPanel+0xc0`), a vertical,
   3-column, optionally wrapping flow layout of card Components (MusicCard 134×190, header
   and function cards, blanks). Every child is a real object (no virtualised slots); the
   cursor is `GridPanel+0x168`. Scrolling is GridPanel's generic *follow-target offset*:
   each frame `offset(+0x150/+0x158) += (target(+0xe8/+0xf0) − pos(current) − offset) × rate(+0x120 = 0.75)`,
   snapped when within 1 px (`follow_target_offset 0x4bad0`, Ghidra-verified; per-frame,
   **not** dt-scaled). MusicPanel sets target y = **280**.
3. **Absolute jump already exists:** `CandidatePicker::find_nearest_valid(grid, index)`
   (`0x49850`, Ghidra-verified) sets the cursor to an index (nearest selectable), runs
   `update_selection` (deselect old / select new, ring-wrap compensation) and the next
   frame's easing scrolls there. The game itself uses it for every relayout restore
   (`MusicListGenerator::restoreSelection 0x19ac00`), filter panels, folder panel. Selecting a
   MusicCard (`MusicCard::select 0x15d1d0`) immediately calls `set_current_song` and fires
   event 7 (preview). **This is the tap-to-select primitive.**
4. **`play_sound_effect(mgr+0xc0, id)` (`0xfc8f0`) is not a sound call — it is the screen's
   event bus** (`unordered_map<int, map<hash, function<void()>>>`); the View registers ~25
   semantic actions on it (open folder/music/difficulty window, decide song, decide
   difficulty → stage, back, open/toggle option/filter/stage-skip panels, sort step,
   preview, BGM…). Cards' own callbacks call it too (Back header → 8, Random → 0xc, Filter
   card → 0x14, Skip → 0x16). Firing an id = performing that action. Unique 20-byte
   prologue AOB in all three builds.
5. **Input model:** `InputEvent` = `{std::set<int> keys @0, player @0x20, consumed-counter
   @0x24, is_pressed @0x28}` — **no coordinates** (the old "+0x20/+0x24 = x/y" guess is
   wrong). Components register closures per key code with
   `input_event_fire_on_key(ev, code, fn)` (`0x460f0`); the first match whose counter is 0
   wins. `send_key_event({component, key, player})` (`0x4e640`, Ghidra-verified) builds a
   one-key pressed event and calls the component's slot 4 — a ready-made, allocator-correct
   **logical-key injector**. `send_key_to_grandparent` (`0x1a5d20`) is the game's own
   **dry-run probe** ("would anyone accept key k now?", is_pressed=false, returns
   counter>0) used by the TenkeyPanel to grey out shortcut keys.
6. **Logical key codes** (VERIFIED from `pads_poll` / dispatcher / View): 0 START, 1 LEFT,
   2 RIGHT, 3 UP, 4 DOWN, 9..19 keypad 0–9 and "00"; `+0x40` long-press start, `+0x80`
   long-press release, `+0x20` release (START only has long-press). The keypad is a full
   shortcut layer on song select: 1 target-panel cycle, 2 difficulty +1 ("dif_down"),
   3 sort, 4 flare/side window, 5 difficulty −1 ("dif_up"), 6 filter, 7 back, 8
   single/double, 9 options. The View also synthesises 7 from UP+DOWN, 9 from long START,
   6 from LEFT+RIGHT. ⇒ most "open panel" taps can be done by injecting a logical key.
7. **VirtualButton (20260915 layout, corrected):** `+0xc0` SE name, `+0xe8`
   `function<bool()>` enabled predicate (impl ptr `+0x100`), `+0x108` `function<void(bool)>`
   focus callback, `+0x128` `function<void(InputEvent)>` action (impl ptr `+0x140`), size
   0x148. Action fires only for key 0 while the button is the grid's current child. They
   are *logical* focus targets; their visuals are separate AFP clips. Constructed in only
   four places (filter category grid ×2, one per filter item group, dan-entrance ×3,
   stage-skip ×2) — they are **not** a general per-element touch layer.
8. Difficulty select is a **per-player AFP-drawn panel** (no Component geometry per slot):
   tap targets come from the clips `difficulty%dp_usr/dif%02d_usr`; on-screen slot k maps
   to `DifficultyPanel+0x1b8 difficulty_values[k]`; per-player index at `+0x1b0[p]`;
   `step_difficulty_sides(panel, p, delta)` (`0x114cf0`) moves by any delta and respects the
   "coupled" lock.
9. All 36 song-select RTTI type names and 21 key string anchors checked exist in
   **20261124** and **20250805** (except `GradePanel`/`GradePreparePanel`, absent in
   20250805 — dan entrance is newer).

---

## 1. Screen inventory

### 1.1 Object graph (VERIFIED, `View::OnStart 0x10b2e0`)

```
SelectMusicSequence (agcs::Sequence; vftable 0x36e638)
  +0xb0  SelectMusicManager*  (0x400 B; global select_music_manager 0x6f2d50)
  +0xb8  View*                (modpack: selectmusic_view_child_offset, 0x90 ≤20260324 / 0xb8 ≥20260421)
  +0xc0  TimerActor*
View : Component (0x4a0 B; vftables 0x36efa8 / 0x36eff0)
  +0xc0  unique_ptr<InputEventDispatcher>     (child; callback → View::handleInput)
  +0x1e0 bool difficulty_entered              (decided lock-out)
  +0x3c0 weak_ptr open_widget   (overlay that owns input: option/filter/stage-skip)
  +0x3d0 weak_ptr shown_widget  (window receiving input: folder/music/difficulty/overlay)
  +0x3e0 vector<weak_ptr<Component>> listed_panels (all panels below, also children)
  +0x400 GuideFrame  +0x410 MusicInfoPanel  +0x420 SidePanel  +0x430 FolderPanel
  +0x440 MusicPanel  +0x450 DifficultyPanel (or a folder-specific replacement)
  +0x460 FilterPanel +0x470 SortPanel  +0x480 OptionPanel  +0x490 StageSkipPanel
```

All panels are full-screen Components: their ctor "default positions" are actually sizes and
every one reads **1280×720** (Ghidra: `difficulty_panel 0x474a30`, `option 0x477910`,
`side_panel 0x479890`, `folder_panel 0x475cf0`, `stage_skip 0x478270`, `music_info 0x476c90`,
all `(1280.0, 720.0)`). Panel positions are 0,0; their children carry the real geometry.

`SelectMusicManager` (decomp `include/types/SelectMusicManager.h`; modpack calls it
"SelectMusicModel"): `+0x00` difficulty bound, `+0x04/+0x08` per-player difficulty,
`+0x30` sub (callbacks; `+0x50` decide callback, `+0x90` "time-up decide" callback),
`+0xb0` remaining time (double, from TimerActor each frame), `+0xb8` time threshold,
`+0xc0` **event bus**, `+0x118` FrameLockSettings, `+0x128` **window_mode** (0 folder,
1 music, 2 difficulty), `+0x130` current folder item (`shared_ptr<FolderProperty>`),
`+0x150` picked side, `+0x1b0` current chart (`shared_ptr<ChartMetadata>`, the
"highlight" `selectmusic_highlight` reads), `+0x1c1/+0x1c2` relayout dirty flags,
`+0x1c3` folder-switch flag, `+0x288` filtered+sorted chart list, `+0x3f8` sort mode.

### 1.2 Window modes and which widget gets input

`View::handleInput` (`0x10efa0`, VERIFIED) is the single entry for every pad event:

1. if the current folder item allows it (`item+0x1fc`): UP+DOWN pair → re-key as **0x10**;
2. pass the event to **SidePanel** (`+0x420`) then to **shown_widget** (`+0x3d0`);
3. long START (0x40) → re-key **0x12**; LEFT+RIGHT pair → re-key **0xf**;
4. mode 1 and no overlay: keypad 2 (0xb) / 5 (0xe) step the player's difficulty
   (`difficulty_step_up 0x10f6e0` / `down 0x10f580`), keypad 8 (0x11) toggles single/double
   (`toggle_play_style 0x10f840`, not in 2-player mode or coupled lock);
5. mode 1 in ALL MUSIC (`judge_mark_mode == 7`): 0xf → event 0x15 (toggle filter),
   keypad 3 (0xc) → event 0x19 (sort step), each locking that player's input 0.5 s;
6. any mode ≠ 0: 0x12 → event 0x13 (toggle options), locks 0.5 s;
7. overlay open, or nothing to "stay" in: 0x10 → event 8 (back).

| window_mode | shown_widget | opened by event | what the player does |
|---|---|---|---|
| 0 | FolderPanel | 9 `open_folder_select_window 0x10c6a0` | pick a folder (LEFT/RIGHT, START) |
| 1 | MusicPanel (+SidePanel, MusicInfoPanel) | 0xb `open_music_select_window 0x10cd10` | the wheel |
| 2 | DifficultyPanel | 0xd `open_difficulty_select_window 0x10d430` | per-player difficulty + options row |
| overlay | Option / Filter / StageSkip panel (`open_widget` set) | 0x12 / 0x14 / 0x16 | modal |

### 1.3 The event bus (VERIFIED: `View::OnStart`, `SelectMusicSequence::onUpdate 0xfc420`)

`play_sound_effect(select_music_manager->sound /*mgr+0xc0*/, id)` @ `0xfc8f0`
(20261124 `0xfcc30`, 20250805 `0x1032c0`, same 20-byte prologue) calls every closure filed
under `id` by `add_keyed_callback(map, id, fn)` (`0x51f10`).

| id | handler | meaning |
|---|---|---|
| 0 | `selectmusic_sound0_end_or_schedule 0xfc770` | finish the sequence (→ next scene) |
| 1 | `…sound1… 0xfc810` | finish with scene 0x19 |
| 4 | `bind_item_label_box` | folder label box |
| 5 | stop View AudioPlayer | stop preview |
| 6 | `start_custom_bgm 0x10e380` | folder/custom BGM |
| 7 | `play_song_preview 0x10e810` | preview of `mgr+0x1b0` |
| 8 | `view_on_back 0x10d9d0` | back (close overlay / previous window) |
| 9 | `open_folder_select_window` | → mode 0 |
| 0xa | `view_select_folder 0x10c870` | folder decided → relayout wheel, maybe swap DifficultyPanel |
| 0xb | `open_music_select_window` | → mode 1 |
| 0xc | `play_select_music_sounds 0x10d0b0` | **song decided** (voice, timer extension) → fires 0xd |
| 0xd | `open_difficulty_select_window` | → mode 2 |
| 0xe | `view_enter_difficulty 0x10d740` | **difficulty decided** → stops input (View+0x1e0), commits players, 0.2 s later fires 0 |
| 0xf / 0x10 | MusicInfoPanel lock flag on/off | info panel |
| 0x11 | `play_back_sound 0x10dcc0` | re-show the mode's window (= close overlay) |
| 0x12 | `view_show_window_s480 0x10dec0` | open **OptionPanel** |
| 0x13 | toggle: 0x11 if options open else 0x12 | (skipped while an InputLock is held) |
| 0x14 | `view_show_window_s460 0x10e060` | open **FilterPanel** |
| 0x15 | toggle filter (0x11/0x14) | |
| 0x16 | `view_show_window_p490 0x10e240` | open **StageSkipPanel** |
| 0x17 | toggle stage skip (skipped while locked) | |
| 0x18 | `view_step_s470_value 0x10e1a0` | sort: next mode of SortPanel's list (0,2,3,1,5), relayout |
| 0x19 | → 0x18 | |

Handlers do **not** re-check the gates `View::handleInput` applies (mode, folder type,
overlay open, InputLock). A touch layer firing ids directly must replicate those gates — or
inject logical keys instead (§4.4).

### 1.4 Per-component inventory

| Component (RTTI `…@selectmusic@sequence@@`) | On screen / when | Input it handles (codes) | Notes / addresses @20260915 |
|---|---|---|---|
| `SelectMusicSequence` | scene host | — | ctor `0xfc1b0`, step `0xfc420` (builds manager, View, TimerActor) |
| `View` | root | §1.2 | ctor `0x10adf0`, OnStart `0x10b2e0`, onUpdate `0x10ee30`, handleInput `0x10efa0` |
| `MusicPanel` | the wheel column, 402×720 at x=439 | gate `+0x129 input_ready`; UP/DOWN feed ClampedStepper; forwards to grid; 0x10 → jump to first enabled child | ctor `0x1609b0`, relayout `0x160f90`, OnStart `0x1612e0`, onUpdate `0x161470`, handleInput `0x160c50`, setActive `0x1616a0` |
| `GridPanel` (`@sequence@@`) | generic list/grid | 3 UP, 4 DOWN, 1 LEFT, 2 RIGHT via `+0x178/+0x198/+0x1b8/+0x1d8`; forwards the event to the current child | ctor `0x48cb0`, handleInput `0x49010`, OnStart `0x4bd30`, onUpdate `0x4bd90`, vftable `0x35fcb8` |
| `MusicCard` | song card 134×190 | key 0 = decide (gate `+0xf0`) | ctor `0x1599d0`, handleInput `0x15c840`, decide body `0x15c890`, select `0x15d1d0`, onUpdate `0x15cf00`; chart at `+0x148` |
| `FolderHeaderCard` ("Back") | full-row header 402×~74 | keys 0 and 0x10 → callback (event 8) | handleInput `0x112990` |
| `FilterCard` ("Filter"), `SortCard` | header rows in ALL MUSIC | key 0 → event 0x14 / none | Button subclasses |
| `FunctionMenuCard` ("Menu") | full row 402×32 at wheel end (ALL MUSIC) | key 0 toggles FunctionCards' `+0xb8` | `0x113470`, toggle `0x1134b0` |
| `FunctionCard` ("Random", "Skip", fillers) | 134×32, hidden until Menu | key 0 → callback (Random: random chart + 0xc; Skip: 0x16) | handleInput `0x113bf0` |
| `BlankCard`, `SpaceCard`, `CenterBackground`, `EmptyContentCard` | fillers / empty-filter card | Empty: key 0 → 0x14 | |
| `MusicListGenerator`, `ExtraSaviorListGenerator`, `GalaxyBraveListGenerator`, `GradeListGenerator` | fill the wheel per folder kind | — | generate `0x1996a0`, restoreSelection `0x19ac00` |
| `ScrollBar` | wheel scroll bar ("music_card_scroll_root"/"scroll_usr") | — | ctor `0x190710`, onUpdate `0x190b70` (eases ½/frame toward MusicPanel's range) |
| `MusicInfoPanel` | song info (jacket, BPM…) | — | follows `mgr+0x1b0`; build `0x15eb60` |
| `SidePanel` | per-side info column ("select_music_root", `side_%dp_usr`) | keypad 4 (0xd) flare/numeric window toggle, keypad 1 (0xa) cycle tenkey/target/text item; forwards to children | handleInput `0x1a2370`, build `0x1a2900` |
| `RecordPanel` / `TenkeyPanel` / `RivalPanel` / `ClosedPanel` | SidePanel items per side ("info", "tenkey", "targetscore", "text") | Tenkey: only redraws on keypad keys | Tenkey refresh `0x1a50f0`, probe `0x1a5d20` |
| `DifficultyPanel` | mode 2, per-player difficulty columns + option row | UP/DOWN difficulty (row 0) or option cursor (row 1); LEFT/RIGHT switch row; START decide | §3 |
| `FolderPanel` / `FolderCard` / `FolderFrame` / `FolderConfirmation` | mode 0 carousel; Frame = yes/no confirm for flagged folders | Panel gate `+0xd0`; cards LEFT/RIGHT; START → card action; Frame LEFT/RIGHT/START | §4.2 |
| `FilterPanel` / `FilterCategoryButton` / `FilterButton` / `FilterHeader` | overlay (filter_root): category column + item grid | §4.3 | handleInput `0x136050`, build `0x137370` |
| `SortPanel` | sort-mode holder (vector {0,2,3,1,5}) | none (sort is event 0x18 / keypad 3) | ctor `0x1910b0` |
| `OptionPanel` / `OptionForm` / `OptionTab` / `OptionElement<T>` / `OptionHispeed` / `OptionItem` | overlay (option_root), one form per playing side | §5 | |
| `StageSkipPanel` (+`VirtualSelectBox`, 2 `VirtualButton`) | overlay: choose a later stage | box LEFT/RIGHT stage, buttons START | OnStart `0x194a20` |
| `GradePanel` / `GradePreparePanel` | dan course wheel / dan entrance (≥ 2026 builds) | GradePanel UP/DOWN/START; Prepare = 3 VirtualButtons | `0x1532a0`, `0x1553b0` |
| `GalaxyBrave*` | Galaxy Brave mode cards in the wheel | GalaxyBraveCard nudges grid `+0x150` | `galaxy_brave_card_show_detail.cpp` |
| `GuideFrame` | bottom operation guide | — | |
| `InputLock` | per-player 0.2 s input lock (0x60 B, ×2 in dispatcher) | — | ctor `0x4cc20`, `lock_input 0x4cc60` |
| `InputEventDispatcher` (`@sequence@@`) | pad → InputEvent | — | ctor `0x4cdf0`, onUpdate `0x4d1d0` |

---

## 2. The wheel (MusicPanel + GridPanel + MusicCard + MusicListGenerator + ScrollBar)

### 2.1 List model (VERIFIED, `MusicListGenerator::generate 0x1996a0`)

The wheel's entries are the **children of the GridPanel** at `MusicPanel+0xc0`, in this
order (ALL MUSIC = `play_frame_state->judge_mark_mode == 7` "full"):

```
FolderHeaderCard "Back"        width 402 (one row)
[full] SpaceCard (402×7), FilterCard "Filter" (layout "filter" of res 0x17), SortCard (402×0)
MusicCard × N                  134 × 190, 3 per row, chart in card+0x148
EmptyContentCard (if N == 0) / BlankCard × (3 − N mod 3) mod 3
CenterBackground (402×0), SpaceCard ×2
[full] FunctionMenuCard "Menu" (402×32), FunctionCard "Random", ["Skip"], fillers, SpaceCard
```

Card width = `grid_first_offset(grid, n)` = `(grid.size.x − (n−1)·spacing.x)/n` with grid
size 402 → 134 for n=3 (so spacing.x = 0); height = width·190/134. Charts come from
`refresh_charts(mgr)` = `mgr+0x288` (filtered+sorted). Children are reserved 2×N because
when the folder wraps, `layout_grid_panel` (`0x49680`) re-runs `generate` until the content
extent exceeds `GridPanel+0x208` (so a wrapping list is the chart list **repeated**).

- Current index: `GridPanel+0x168` (`cur_index`), previous `+0x16c`, cached current child
  `+0x200`. Wrap flag `+0x12c` = folder item byte `+0x201`, also sets `+0x130/+0x131`
  (`MusicPanel::relayout`).
- Selectable = ISelectable slot 0 true **and** `+0xb8` set (`is_child_selectable 0x4ac50`).
  MusicCard/FolderHeaderCard/FunctionCard(with callback) are selectable; blanks/spaces not.

### 2.2 Visual model and layout math (VERIFIED)

- MusicPanel: size (402, 720); local x = 1280·0.5 − 402·0.5 = **439**, y = ClampedStepper
  offset (below). Grid local pos 0 → grid world = (439, y).
- `GridPanel::onUpdate 0x4bd90` → `follow_target_offset 0x4bad0` → `layout_items 0x4ad10`:
  every frame positions are recomputed **from scratch** (flow layout, main axis x since
  `use_y_axis +0xc0 = 0`, cross axis y; algorithm in `docs/filter_menu_system_research.md`
  §3.1, matches decomp), then the scroll offset is added to every child's `+0x88/+0x90`.
- Scroll offset: `follow (+0x100)` = true, `target (+0xe8/+0xf0)` = (0, **280**) (set in
  `MusicPanel::relayout`), `rate (+0x120)` = **0.75** (GridPanel ctor), offset `+0x150/+0x158`:
  `offset += ((target − cur.pos) − offset) · rate`; if `|offset − (target − cur.pos)| < 1.0`
  (`DAT 0x390250` = 1.0) or the snap flag (dirty) → `offset = target − cur.pos`.
  ⇒ the current card's top edge sits at y≈280 (card spans 280..470, centre ≈375). Per-frame
  easing, ~5 frames to settle at 60 fps; **faster at higher frame rates** (not dt-scaled).
- Ring wrap: with `+0x130` set, `layout_items` moves any line farther than half the content
  extent from the current item by ±extent; `update_selection 0x4b840` adds/subtracts one
  extent to the offset when an index jump crosses more than half the ring, so jumps take the
  short way round.
- No per-card scale/rotation: cards are flat 2D. MusicCard::onUpdate places its clip at
  `floor(world+0.5) + size/2` (`SetPositionP`), so **component rect == drawn card rect**.
- Visible count: cards whose rect meets the 1.4× screen are "in view"; rows are 190 px
  (+ any `+0xd8` spacing, see OPEN) → ~4 rows (≈12 cards) on screen.
- On entering view, MusicCard slot 3 (`0x15d140`) loads its clip after the IDelayAnimation
  delay set by `relayout` (`delay = 0.8 − clamp(0.75·x/1280 + 0.25·y/720)·1.2`).
- ScrollBar (`+0xc8` of MusicPanel): `scroll_usr` frame = MusicPanel's mapping of the grid's
  `+0x220` range (size = max(0.05, span), pos = (1 − size)·range.x/(1 − span)), eased ½/frame.

### 2.3 Movement, repeat and acceleration (VERIFIED)

- Keys: UP/DOWN (3/4) → `+0x178/+0x198` → `find_nearest_value_change_index(±1)`
  (`0x4a5b0`: the next row, landing in the nearest column via `+0x1f8`); LEFT/RIGHT (1/2) →
  `step_slot_back 0x49e40` / `step_node_forward 0x49cc0` (±1 selectable index).
- Hold repeat (dispatcher `0x4d1d0`): a menu button held ≥ its threshold (default 200 ms;
  START 500 ms long-press instead) re-sends its code via `run_then_lock` every time the
  player's InputLock (0.2 s, `InputLock+0x58`) is free ⇒ ≈5 steps/s, no acceleration curve.
- "Acceleration" visual: `ClampedStepper` (`apply_set_step 0x190580`) on `MusicPanel+0xe0`:
  each UP/DOWN within 0.2 s of the previous one counts; after 10 such, the panel's y offset
  steps ±60 per press, clamped ±160, halved every frame after 0.2 s idle
  (`MusicPanelParam +0x110 = {60, 160, 0.2, 10}`). It only shifts the panel
  (`MusicPanel+0x90`), not the cursor.
- Move SE: when `cur_index` changed, the folder item's "move" SE (fallback
  `se_select_music_move`) plays (≥ 20 ms apart).

### 2.4 Settle / selection side-effects (VERIFIED)

There is **no "settle" event**. Selection is immediate: `update_selection` calls the new
card's ISelectable `select(true)`; `MusicCard::select 0x15d1d0` → `set_current_song(mgr,
chart)` (`0xffe30`: writes `mgr+0x1b0` and `play_frame_state+0x18` game id) → stores both
players' chart levels → fires **event 7** (`play_song_preview`). MusicInfoPanel, header
card, DifficultyPanel refreshers (and the modpack's `selectmusic_highlight`, `wheel_cards`)
follow `mgr+0x1b0`. Clip labels: "change" (selected) / "loop" (deselected).

### 2.5 Answers (a)–(d)

| need | entry point | how |
|---|---|---|
| (a) move ±N | `find_nearest_valid(grid, cur ± N)` (`0x49850`) or N× logical LEFT/RIGHT | index arithmetic over children; rows = ±3 for music cards but header rows are full-width — prefer stepping to an *index you picked by geometry* |
| (b) jump to index | **`find_nearest_valid(grid, idx)`** — the same call the game uses after every relayout (`restoreSelection 0x19ac00`, FilterPanel `0x137370`, FolderPanel `select_first_matching_child 0x49930`) | game thread, panel `input_ready` set, mode 1, no overlay |
| (c) continuous offset (drag) | GridPanel `+0x150/+0x158` offset with `+0x120` rate | see §2.6 |
| (d) decide | logical key 0 to the View (`send_key_event 0x4e640`) → GridPanel → current MusicCard → `music_card_decide_label 0x15c890` ("decide" label, 0.1 s later event 0xc → 0xd difficulty window) | or fire event 0xc directly (bypasses MusicCard `+0xf0` gate) |

Alternative "jump via relayout" path (VERIFIED): set `play_frame_state+0x18` (game id) and
`mgr+0x1c2` (charts_stale) → next `MusicPanel::onUpdate` relayouts and
`restoreSelection` scores children (same song = 1..3, same difficulty = 3, named = 4) and
`find_nearest_valid`s the best. Heavier (rebuilds all cards, 1 s input_ready delay) — use
only for "jump to song X not in the current list".

`ClampedStepper` is visual only (not needed for touch; a drag could reuse it for inertia
feel). The Random card does **not** move the cursor: it sets `mgr+0x1b0` to a random chart
and fires 0xc (decide) directly (`docs/random_song_entry_research.md` matches).

### 2.6 Drag / fling design notes (INFERENCE, needs cabinet test)

- *Row-stepped drag (low risk):* accumulate finger dy; every ±row_h (190) crossed, call
  `find_nearest_valid(grid, index_of_card_in_same_column_next_row)`. The native easing
  (0.75/frame) animates; preview restarts per row exactly like holding UP/DOWN. Fling =
  emit decaying row steps. Uses only the in-game jump primitive.
- *Pixel-follow drag (higher fidelity):* during a drag set `rate (+0x120)` to 0 and write
  `offset.y (+0x158) = (target.y − cur.y) + drag_dy` each frame before `GridPanel::onUpdate`
  (snap only triggers when < 1 px from target); when `|drag_dy|` exceeds half a row, move
  the cursor one row and subtract the row pitch from `drag_dy` (offset stays continuous
  because `target − cur.y` changes by the same pitch). On release restore 0.75 and let it
  ease. Must restore the rate on every exit path (scene change, panel opens). Preview churn:
  each row crossing fires event 7; consider suppressing preview until release (MovieClip/
  BGM ownership is in `movie_policy`/song_rate — coordinate, do not add a second detour).
- Wrap: rely on `update_selection`'s ring compensation; never write `+0x168` directly
  (skips deselect/select and the wrap fix).

---

## 3. Difficulty selection

### 3.1 In the wheel (mode 1) (VERIFIED)

Stored in `SelectMusicManager+0x04 + 4·player` (`PlayerValues.vals`), bound `+0x00`.
Keypad 2 (code 0xb) → `difficulty_step_up 0x10f6e0` (+1, or next existing chart slot via
`step_to_set_slot 0x1a73e0`), keypad 5 (0xe) → `difficulty_step_down 0x10f580`; lower
bound 1 in DOUBLE (no beginner). `clamp_store_player_value(mgr, v, p)` (`0xfd270`) is the
setter. MusicCards' ReactiveAction getters read `+0x04[p]` and refresh their difficulty art.

### 3.2 DifficultyPanel (mode 2) (VERIFIED, `decomp:.../DifficultyPanel.cpp`)

- Built when shown (`difficulty_panel_create 0x115410`): AFP root clip
  `"music_difficulty_root"` (`+0xc0`); `difficulty_values (+0x1b8)` = the chart's existing
  kinds 0..4 (skip 0 in DOUBLE, ≤ bound); per-player index `i1b0 (+0x1b0)[p]`; row
  `i1a8 (+0x1a8)[p]` (0 = difficulty list, 1 = option row); option cursor `+0x1d8[p]`
  (item 0 "options" always, item 1 "back" only while `mgr+0xb0 > mgr+0xb8`); ready flags
  `+0xe0/+0xe1`; `is_active +0x2e0` (set 0.3 s after create); `decided_once +0x2e1`.
- Input (`handleInput 0x1147d0`, per event player): UP (3) / DOWN (4): row 0 →
  `step_difficulty_sides(p, −1/+1)` (`0x114cf0`, steps both players when
  `play_frame_state+0xd0 lock` is 1 or 2), row 1 → `move_cursor 0x1150f0`; LEFT/RIGHT (1/2)
  → `step_option 0x115280` (row 0↔1; mirrored for P2); START → `decide(p) 0x114930`.
- Decide: row 0 sets ready[p]; when every playing side is ready → `all_decided 0x114b90`
  (stores `difficulty_values[i1b0[p]]`, prepares stages, message 0x1007, event 0xe).
  Row 1: item 0 → event 0x12 (options), item 1 → event 8 (back).
- Layout: 5 slots per player drawn by AFP: `difficulty%dp_usr/dif%02d_usr` (visible for
  slot < count), labels `loop_NN`, move animation `in_up/in_downNN` on
  `difficulty%dp_usr`; ready `ready_%dp_usr`; option row `option%dp_usr/item%d_usr`.
  **Slot k ↔ difficulty_values[k]** (not the kind id). No Component geometry for slots —
  hit rects must come from the AFP clips (rendering agent's AFP query).
- Semantic set: `step_difficulty_sides(panel, p, k − i1b0[p])` — `difficulty_panel_step_difficulty`
  (`0x114d60`) clamps any delta into range and plays the move SE once. Or inject |Δ|
  logical UP/DOWN keys for player p (respects `is_active`).

---

## 4. Panels: open/close, focus, grids

### 4.1 Opening (VERIFIED)

| panel | pad | keypad | event | gate (View::handleInput) |
|---|---|---|---|---|
| Options | hold START (0x40→0x12) | 9 | 0x12 open / 0x13 toggle | mode ≠ 0, item `+0x1fc` |
| Filter | LEFT+RIGHT (→0xf) | 6 | 0x14 open / 0x15 toggle | mode 1, ALL MUSIC (or modpack `filter_menu` folder) |
| Sort step | — | 3 | 0x18 / 0x19 | mode 1, ALL MUSIC, no overlay |
| Stage skip | via "Skip" FunctionCard | — | 0x16 / 0x17 | card shown only when `ordinary_stage_side_state_set` |
| Back / close | UP+DOWN (→0x10) | 7 | 8 | overlay open, or a window to go back to |
| Folder window | "Back" header (START/0x10) | — | 8 → 9 | |
| Side item cycle / flare window | — | 1 / 4 | (SidePanel lambdas) | item `+0x1fe` |
| Single/double | — | 8 | (View lambda) | 1-player, not coupled |

Focus: overlays set `View+0x3c0 open_widget` and `+0x3d0 shown_widget`;
`view_clear_w3c0_unflag_items 0x10c3e0` clears `+0xb8` on every listed panel, then the new
window's `component_set_flag(…, true)` (`0x468d0`). Panels drop input while their own
ready flag is clear (MusicPanel `+0x129`, FolderPanel `+0xd0`, FilterPanel `+0x110`,
OptionPanel `+0xc0`, DifficultyPanel `+0x2e0`), each set 0.3–1 s after opening. Arbitration
inside an event is "first `input_event_fire_on_key` match wins" (`counter +0x24`).
`InputLock` gates repeats and the keypad group only (0.2 s after every event; 0.5–1 s after
panel toggles).

### 4.2 FolderPanel (mode 0) (VERIFIED, `FolderPanel::build 0x146eb0`)

Horizontal GridPanel (`+0xc0`, `use_y_axis = 1`: one 244×270 card per column), target =
position of AFP clip `current_folder_usr` in `folder_layout_root` (frame label
"duo"/"single_left"/"single_right"); UP/DOWN handlers removed. `FolderCard::handleInput
0x13ff30`: START → card action: plain folders fire **event 0xa** (folder decided); flagged
folders (`item+0xd8`) arm `FolderFrame` (`+0xc8`) as a confirm dialog (`FolderFrame::handleInput
0x13ec70`: LEFT/RIGHT choose, START confirm/cancel). Selecting a card runs the folder's
select callback + voice. Tap = `find_nearest_valid(folder_grid, i)` then key 0.

### 4.3 FilterPanel (VERIFIED, `0x136050`, `0x137370`; geometry in `docs/filter_menu_system_research.md`)

Two GridPanels: **category grid `+0x220`** (FilterCategoryButtons 232×32 + 2 VirtualButtons:
"return" → event 0x11, "deselect all" (Reset) → clear all) and **item grid `+0x228`**
(FilterButtons in a 216×266 flow area; cell templates 220/108/72/54/42 × 26; one Reset
VirtualButton per category, sized to the whole area). Focus flag `+0x230` (true = category).
Category START (IPressable) moves focus to the items; LEFT/RIGHT at the item grid's edge
returns to categories. START+direction = range select (anchor `+0x218`); keypad 0 toggles
the folder-switch flag; key 0x13 resets "Reset"-tagged children. FilterButton toggling goes
through its `+0xf8` `function<void(bool)>` (`filter_set_value`, clears the current chart).
Tap = set focus grid (`+0x230`), `find_nearest_valid(grid, i)`, then key 0 (category press /
button toggle). Saved indices `+0x234/+0x238` survive reopen.

### 4.4 VirtualButton wiring @20260915 (VERIFIED decomp + Ghidra)

Fields: see §0.7. Ghidra: `VirtualButton::handleInput 0x4fff0` tests `[this+0x140]` (onInput
impl) and fires with code 0; `isSelectable 0x4ffd0` (entered at the `+0x28` ISelectable
base) tests `[base+0xd8]` = object `+0x100` (enabled impl) and calls its predicate, else
true. Same `+0x140` prologue found uniquely in 20261124 (`0x4f620`) and 20250805
(`0x127350`). (The 20260721 table in `docs/touchscreen_native_feasibility.md` §3.3 mixed
ISelectable-relative offsets; use these.)

All construction sites:

| site | buttons | onInput (key 0) | enabled | visual clip |
|---|---|---|---|---|
| `FilterPanel::r00 0x137370` | "return" (System) | event 0x11 (close) | — | `button_return_usr` in filter_root |
| same | "deselect all" (Reset, System) | `filter_clear_all_on_input` | — | `switch_usr/button_usr` |
| filter item builder (per category; `x-4a1d5fac-standin_11f600_3.cpp`) | group Reset (size = item area) | clear group (and all if folder-switch), set picked side, clear chart, event 0x11 if folder-switch | — | `switch_usr/button_usr` |
| `GradePreparePanel::OnStart 0x1553b0` | challenge | `dan_entrance_close` | — | dan entrance clip |
| same | back | event 8 | `mgr+0xb0 > mgr+0xb8` | |
| same | option | event 0x12 | — | `button_option` |
| `StageSkipPanel::OnStart 0x194a20` | left | event 8 | — | `button_l…` |
| same | right | `select_entry_or_error` | `cur < panel+0xf0` | `button_r_usr` |
| same (`VirtualSelectBox`) | stage stepper | LEFT/RIGHT ±1 within `[+0xc4, +0xc8]`, then `+0x118` | — | `skip_stage_usr` |

Calling `+0x128` directly needs an `InputEvent` by value (std::set) — avoid; select the
button (`find_nearest_valid`) and inject key 0 instead.

---

## 5. Options panel (VERIFIED, `decomp:.../sequence__selectmusic__OptionPanel.cpp`, `option_hispeed_show_speeds.cpp`)

- `OptionPanel` (overlay, root clip `option_root`, gate `+0xc0` 0.3 s after open) holds one
  `OptionForm` per **playing side** (`+0x100[2]`); a form only accepts events of its
  `player (+0x228)`. Each form's row list is a wrapping vertical **GridPanel at
  `OptionForm+0x230`** sized/positioned from AFP `<option_%dp_usr>/dummy_item_usr`
  (`OptionForm::r00 0x18e3a0`). Rows = `OptionTab` (tab header) + `OptionElement<T>` rows
  (+ modpack rows) — the modpack's `custom_options::builder_hook` appends to the same
  `(form+0x230)+0x68` vector.
- Form input (`0x18e1d0`): UP (3) / DOWN (4) and START step rows (`step_slot_back` /
  `step_node_forward`), long START swallowed; the event is also given to the grid → the
  current row.
- Row input: `OptionElement<T>::handleInput` (`0x163400` int kind; `bind_key_pair_callbacks`)
  LEFT/RIGHT = value ∓/± `step (+0x08 = 1)`, START+LEFT/RIGHT = ± `steps (+0x0c = 10)` via
  `move_cursor(Cursor*, delta) 0x180620`; `OptionTab::handleInput 0x161a50`: START = next
  tab, on the last ("exit") tab START → event 0x11 (close).
- Modpack rows: slot 4 replaced by `advance_value_enum_trampoline` (`src/services/custom_options/rows.rs`),
  so injecting logical LEFT/RIGHT to the *current row* works for native and modpack rows
  alike. `options_scroll` masks rows outside its 7-row window with `+0xb8 = 0`; a tap on a
  masked row must go through the scroll driver (masked children are not selectable and
  have stale geometry).
- Touch mapping: tap row → `find_nearest_valid(form+0x230 grid, row_index)`; tap ± →
  inject key 1/2 for that form's player (or `move_cursor(state, ±1)` for native rows);
  tap tab → step with START (no direct "go to tab" primitive found; tab filter is
  `tab_filter_fn` owned by `custom_options::filter_hook`).

## 6. Tenkey panel (VERIFIED, `decomp:.../TenkeyPanel.cpp`)

Not PIN entry: on song select the `TenkeyPanel` is a **per-side shortcut legend** in the
SidePanel (`side_%dp_usr/tenkey%dp_usr/tenkey<0..9|00>_usr`, num bitmap
`musi_tenkey_num_<k>`, function bitmap `musi_tenkey_<fn>`): 1 target, 2 dif_down, 3 sort
(+ current sort bitmap), 4 flare, 5 dif_up, 6 filter, 7 back, 8 double/single (hidden in
2-player mode), 9 option; 0 and 00 blank. Each key's "available" state (`loop` vs
`loop_off`) is a ReactiveAction whose getter is `send_key_to_grandparent(side, key)`
(dry-run into View::handleInput). Layout: a 3×4 keypad inside the side column, from AFP.
For touch it doubles as (1) a ready-made tappable shortcut pad (tap key k = inject logical
key 9+k for that side), (2) the enable oracle for any shortcut.

## 7. Timers, lock-outs, 2-player

- **Timer** (VERIFIED): `SelectMusicSequence+0xc0 TimerActor` → `mgr+0xb0` remaining each
  frame. When it reaches ≤ 0 the View's ReactiveAction fires `view_folder_toggle 0x10ec60`:
  mode 2 → force all_decided; mode 0 → apply the current folder; then a random chart if none
  and event 0xc. Song decide (`0x10d0b0`) raises the timer to `mgr+0xb8` when below it
  (INFERENCE: difficulty-select grace time); "back" is offered only while `+0xb0 > +0xb8`.
- **Decided lock-outs:** `View+0x1e0` (after event 0xe nothing is processed), MusicCard
  `+0xf0` (0.1 s), `DifficultyPanel+0x2e1`, dispatcher `enabled (+0xc0)` = stage idle
  (`View::onUpdate`), `player_enabled[p] (+0xe8)`, InputLock `locked` at
  `dispatcher+0xf0+0x60·p+0x50`.
- **2-player** (VERIFIED): `play_frame_state->mode == 1` = both sides entered, else `end`
  = the single side. **One shared wheel/cursor** (one MusicPanel grid; either player moves
  it); folder and filter panels shared (filter records `picked_side`); **per-player**:
  difficulty (`mgr+0x04[p]`), DifficultyPanel rows/cursors/ready, OptionForms, SidePanel
  items. `lock 1/2` (`+0xd0`) couples difficulty steps and disables style toggle.
  `kind (+0x04)` 0 single / 1 double. Touch side attribution: per-side panels by x (left
  half P1 / right half P2 as drawn by `*_1p_usr`/`*_2p_usr` clips); shared panels use the
  entered side; respect the multiplayer-bot phantom side (`multiplayer_bot::is_bot_side`).

## 8. Existing hit geometry

| element | source | values |
|---|---|---|
| any Component | `world_pos 0x467a0` (+0x88/+0x90 chain) + size `+0xa0/+0xa8` | 1280×720 logical |
| wheel column | MusicPanel | x 439..841, y 0..720 (+ClampedStepper y) |
| music card | child of `MusicPanel+0xc0` | 134×190, current card top at y≈280 |
| header rows | FolderHeaderCard / FilterCard / FunctionMenuCard | 402 wide; heights 74·402/404, layout "filter", 32 |
| function cards | FunctionCard | 134×32 |
| folder card | child of `FolderPanel+0xc0` | 244×270, anchor `current_folder_usr` |
| filter category / item | `FilterPanel+0x220/+0x228` children | 232×32 / 220,108,72,54,42 × 26; areas from `dummy_conditions_usr` (232×352) and `switch_usr/dummy_choice_usr` (216×266) |
| option row area | `OptionForm+0x230` | from `<form>/dummy_item_usr` |
| difficulty slots, ready, option items | AFP only | `difficulty%dp_usr/dif%02d_usr`, `ready_%dp_usr`, `option%dp_usr/item%d_usr` in `music_difficulty_root` |
| tenkey legend | AFP only | `side_%dp_usr/tenkey%dp_usr/tenkey%s_usr` in `select_music_root` |
| VirtualButton targets | AFP visuals | `button_return_usr`, `switch_usr/button_usr`, `button_r_usr`, dan `button_option` |
| scroll bar | AFP | `music_card_scroll_root` / `scroll_usr` |

The logical 1280×720 → window mapping (custom resolution, CrossOver non-square scaling)
is the rendering agent's area.

---

## 9. Touch interaction → semantic entry point

All calls on the game/render thread from a frame callback, panic-contained, scene 25 only,
with null/readability probes on every pointer (learnings 2026-09-03).

| interaction | target @20260915 | how to call safely | risk |
|---|---|---|---|
| tap visible song card | `find_nearest_valid(grid, i)` `0x49850`; grid = `*(View+0x440)+0xc0` | mode 1, no `open_widget`, `MusicPanel+0x129`, dispatcher enabled, card `is_child_selectable`; i from geometry hit | Low: same call as relayout restore; preview/info refresh are native |
| tap current card again (decide) | `send_key_event({View, 0, p})` `0x4e640` | as above + `View+0x1e0` clear; or fire event 0xc | Low (normal decide path) |
| drag wheel (stepped) | repeated `find_nearest_valid` per row crossed | same gates; rate-limit to ~1 row/frame | Low–Med (preview churn) |
| drag wheel (pixel) | GridPanel `+0x120` rate / `+0x158` offset | restore rate on every exit; never touch `+0x168` directly | Med (layout recomputed every frame; build-stable offsets need a derivation) |
| tap Back header / Random / Skip / Menu | select card + key 0 | as tap+decide | Low |
| tap difficulty slot k (mode 2) | `DifficultyPanel::step_difficulty_sides(panel, p, k − *(panel+0x1b0+4p))` `0x114cf0` | `is_active +0x2e0`, row `+0x1a8[p]==0`, k < size of `+0x1b8` | Low–Med (this-call; or inject UP/DOWN ×|Δ|) |
| confirm difficulty | key 0 for player p | `is_active` | Low |
| tap difficulty in mode 1 | key 0xb/0xe for p (keypad 2/5) | View gates | Low |
| open options / filter / sort / back | logical key 0x12 / 0xf / 0xc / 0x10 to View, or keypad pinpad injection 9/6/3/7 | View::handleInput applies all gates; or event 0x12/0x14/0x18/8 with replicated gates | Low (key) / Med (event) |
| tap folder card | `find_nearest_valid(*(FolderPanel+0xc0), i)` + key 0 | mode 0, `FolderPanel+0xd0` | Low |
| tap filter chip / category | set `FilterPanel+0x230`, `find_nearest_valid(+0x220 or +0x228, i)`, key 0 | `+0x110` | Med (focus flag write; range-select state `+0x218` must be −1) |
| tap filter return / deselect-all | select the VirtualButton in category grid + key 0 (or event 0x11) | `+0x110` | Low |
| tap option row | `find_nearest_valid(*(OptionForm+0x230), row)` | `OptionPanel+0xc0`; cooperate with `options_scroll` mask | Med |
| tap option ± | key 1/2 for the form's player | | Low |
| tap tenkey legend key k | key 9+k for that side (probe first with `send_key_to_grandparent`) | | Low |
| "is X allowed now?" | `send_key_to_grandparent({p, side_child}, key)` `0x1a5d20` | any Component whose grandparent is the View (a SidePanel child) | Low (dry run) |

Notes: `send_key_event` bypasses InputEventDispatcher's InputLock/`enabled` — check them
yourself (`dispatcher = *(View+0xc0)`). Injecting through the proven digest/pinpad path is
the zero-new-anchor alternative for keys that exist physically (START, menu arrows, keypad).

---

## 10. Anchors

RTTI name strings (`.?AV…@selectmusic@sequence@@` unless noted) — Ghidra string search:

| type | 20260915 | 20261124 | 20250805 |
|---|---|---|---|
| SelectMusicSequence | 0x48dec0 | 0x48ebc0 | 0x453840 |
| View | 0x4903e8 | 0x491138 | 0x455c28 |
| MusicPanel | 0x4a10e8 | 0x4a1de8 | 0x464a38 |
| MusicCard | 0x4a0a00 | 0x4a1700 | 0x464350 |
| MusicListGenerator | 0x49bc38 | 0x49c938 | 0x460ca8 |
| ScrollBar | 0x4ba548 | 0x4bb248 | 0x47d1e8 |
| DifficultyPanel | 0x491aa0 | 0x4927a0 | 0x4571d0 |
| FolderPanel / FolderCard / FolderFrame | 0x49c6e8 / 0x49a910 / 0x49aaa0 | 0x49d3e8 / 0x49b610 / 0x49b7a0 | 0x4614c8 / 0x45ff28 / 0x4600b0 |
| FolderHeaderCard / FunctionCard / FunctionMenuCard | 0x491270 / 0x4912b0 / 0x491230 | 0x491f70 / 0x491fb0 / 0x491f30 | 0x456ab0 / 0x456af0 / 0x456a70 |
| FilterPanel / FilterButton / FilterCategoryButton / FilterCard | 0x499710 / 0x4969a8 / 0x4997c0 / 0x492780 | 0x49a410 / 0x4976a8 / 0x49a4c0 / 0x493480 | 0x45ed70 / 0x45bf88 / 0x45ee60 / 0x457e00 |
| OptionPanel / OptionForm / OptionTab | 0x4ba168 / 0x4ba1a0 / 0x4a1df0 | 0x4bae68 / 0x4baea0 / 0x4a2af0 | 0x47ce08 / 0x47ce40 / 0x465760 |
| SortPanel / SortCard | 0x4bb680 / 0x4926b0 | 0x4bc380 / 0x4933b0 | 0x47e320 / 0x457d30 |
| SidePanel / TenkeyPanel / RecordPanel / RivalPanel / ClosedPanel | 0x4be610 / 0x4bea80 / 0x4bdbd0 / 0x4bdf70 / 0x4bd758 | 0x4bf310 / 0x4bf780 / 0x4be8d0 / 0x4bec70 / 0x4be458 | 0x481470 / 0x4818e0 / 0x480a30 / 0x480dd0 / 0x4805b8 |
| StageSkipPanel / VirtualButton / VirtualSelectBox / InputLock | 0x4bc5f0 / 0x482410 / 0x4823d0 / 0x482168 | 0x4bd2f0 / 0x483110 / 0x4830d0 / 0x482e68 | 0x47f380 / 0x45eda8 / 0x47f3c0 / 0x449228 |
| GradePanel / GradePreparePanel | 0x49ebf0 / 0x49eb80 | 0x49f8f0 / 0x49f880 | **missing** |
| GalaxyBraveCard / MusicInfoPanel / GuideFrame | 0x49d6d8 / 0x4a0e40 / 0x49ffc0 | 0x49e3d8 / 0x4a1b40 / 0x4a0cc0 | 0x4624b8 / 0x464790 / 0x4638e0 |
| `GridPanel@sequence` / `InputEventDispatcher@sequence` / `Component@sequence` / `Button@sequence` | 0x481ee8 / 0x482130 / 0x481620 / 0x481cc0 | 0x482be8 / 0x482e30 / 0x482320 / 0x4829c0 | 0x448fa8 / 0x4491f0 / 0x4486e0 / 0x448d80 |

Vftables @20260915 (decomp `facts/gamemdx/names.tsv`): View `0x36efa8`, MusicPanel
`0x376d78`, MusicCard `0x376888`, GridPanel `0x35fcb8`, DifficultyPanel `0x370338`,
FilterPanel `0x372ce8`, FilterButton `0x372c28`, FilterCategoryButton `0x372bb8`,
FolderPanel `0x3742d8`, FolderCard `0x3736b8`, OptionPanel `0x37e0e8`, OptionForm
`0x37e068`, SidePanel `0x37fc38`, TenkeyPanel `0x37ff88`, StageSkipPanel `0x37ec98`,
FunctionCard `0x36fd18`, FolderHeaderCard `0x36fc38`, ScrollBar `0x37e438`,
VirtualButton `0x35fed8`, InputEventDispatcher `0x35fe08`, SelectMusicSequence `0x36e638`.
Derive at runtime via RTTI COL walk from the name strings above.

String anchors present in all three builds (Ghidra): `music_card_scroll_root`,
`scroll_usr`, `music_difficulty_root`, `difficulty%dp_usr/dif%02d_usr`, `in_%s%02d`,
`folder_layout_root`, `current_folder_usr`, `filter_root`, `button_return_usr`,
`option_root`, `option_%dp_usr`, `select_music_root`,
`side_%dp_usr/tenkey%dp_usr/tenkey%s_usr`, `dif_down`, `se_select_music_move`,
`se_select_music_folder_switch`, `se_select_music_difficulty_select_a`/`_b`,
`se_select_music_numerickey_window_in`, `vo_choice_music`, `Music UI Prepare`.

Function prologue AOB probes (first 20 bytes of the 20260915 function searched in the
other builds):

| function | 20260915 | 20261124 | 20250805 |
|---|---|---|---|
| `play_sound_effect` (event bus) | 0xfc8f0 | 0xfcc30 (unique) | 0x1032c0 (unique) |
| `VirtualButton::handleInput` (`cmp [rcx+0x140],0`) | 0x4fff0 | 0x4f620 (unique) | 0x127350 (unique) |
| `follow_target_offset` | 0x4bad0 | 0x4abc0 (unique) | no hit (call rel32 differs; needs wildcards) |
| `find_nearest_valid`, `send_key_event`, `send_key_to_grandparent`, `set_current_song` | 0x49850 / 0x4e640 / 0x1a5d20 / 0xffe30 | generic prologues (many hits) — need longer/wildcarded AOBs or xref derivation (e.g. `find_nearest_valid` = the call in `restoreSelection`, `send_key_to_grandparent` = callee of the TenkeyPanel getter lambda) | same |

Existing modpack anchors to reuse: `selectmusic_model_anchor` (manager global),
`selectmusic_view_ctor` + `selectmusic_view_child_offset` (View), `selectmusic_card_refresh`
(`wheel_cards`), `grid_positional_step_fn` (`find_nearest_value_change_index`-family, used
by `options_scroll`), `component_set_visible`, `selectmusic_difficulty_panel_refresh`,
`filter_panel_builder`.

---

## 11. Open questions

1. Music grid spacing `GridPanel+0xd0/+0xd8` at runtime (assumed 0 → 190 px row pitch);
   who sets it (the folder's GridLayout `begin`?) — read live.
2. Which View member offsets (`+0x3c0/+0x3d0/+0x440…`) and GridPanel offsets drift across
   builds; derive from `View::OnStart` stores and GridPanel ctor before use.
3. Whether `InputLock+0x58` (0.2 s repeat) is changed anywhere (Ghidra writer search).
4. Exact semantics of `mgr+0xb8` (time threshold) and the `play_select_music_sounds`
   timer bump.
5. Does pixel-follow drag (`+0x120 = 0`) interact badly with `update_selection`'s wrap
   compensation or `MusicPanel::relayout` (which resets nothing in the offset)? Cabinet test.
6. FolderPanel grid wrap and spacing; FilterPanel `+0x230` write safety while
   `sweep_start_index (+0x218) ≥ 0`.
7. GalaxyBrave / Grade folders: their cards and `restoreSelection` variants were not
   inspected in depth — confirm tap+key 0 works there.
8. Whether calling `send_key_event` re-entrantly from a frame callback while the
   dispatcher's own `onUpdate` is mid-dispatch is safe (call from a point outside
   `InputEventDispatcher::onUpdate`, e.g. the modpack's `input_manager::on_frame`).
