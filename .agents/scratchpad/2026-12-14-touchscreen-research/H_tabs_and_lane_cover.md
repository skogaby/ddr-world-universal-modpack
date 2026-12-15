# H — Options-tab direct jump (R93) and lane-cover drag (R94)

Read-only research, 2026-12-15. RVAs are file-relative to `0x180000000`, @20260915
unless a build is named. Sources: decomp `decomp:src/gamemdx/...` (20260915),
`decomp:facts/gamemdx/names.tsv`, Ghidra (open programs `gamemdx_20260915.dll`,
`gamemdx_20261124.dll`, `gamemdx_20250805_STOCK.dll`; decompile, function
listing, read_memory and byte-pattern search only). The modpack context is in
`src/mods/touch_controls/controllers/options*.rs`, `gameplay*.rs` and
`src/services/custom_options/filter_hook.rs`.

## Summary

- **A (tabs): a safe direct route exists.** The tab is an `OptionTab` (an
  `OptionElement<int>`), and its live tab is a cursor (`OptionState<int>`) at
  `*(tab+0x1f8)`. LEFT, RIGHT and START all go through one game function,
  `move_cursor(cursor, steps)` (`0x180620`). That function only writes the
  cursor index and value. The visible refresh comes on the tab's next
  `onUpdate` (`0x161bf0`): its item `ReactiveAction` (`+0x208`) sees the new
  current item and runs the change callbacks, and `tab_filter_fn` (build_option_rows
  `<lambda1>`, `0x169e40`) is one of those callbacks. The modpack's
  `filter_hook` detours that callback.
  One `move_cursor(cursor, Δ)` call with the whole Δ therefore produces exactly one
  filter pass for the target tab: no intermediate tabs, and no change needed in
  `filter_hook`. The only thing lost is the game's `se_common_move_01` sound.
  The function is byte-identical on 20250805, 20260915 and 20261124, and every
  anchor below is unique and present on all three builds.
- **B (lane cover): send the game's own move message with a computed Δ.** The
  cover position is not stored on `CoverActor`. It lives in the player's
  `ddr::player::Option`: `+0x70` for the top ("hidden_cover") layer, `+0x74` for
  the bottom ("sudden_cover") layer, and `+0x78` for both together, in units of
  percent of the layer height (0..100, or 0..50 for both). The default after an
  option reset is 10.
  `CoverActor::onReceiveMessage(0x1041, Δ)` (`0x684e0`) reads the value, adds Δ
  (negated for the bottom-only kind), clamps, writes it through the Option
  setter, and re-places the layers synchronously.
  Each layer is pivoted at its centre and placed so that the cover's inner edge
  sits at canvas y = `h·p/100` for the top layer and `h − h·p/100` for the bottom
  layer, where `h` is the layer's AFP height (very likely 720). So
  `p* = round(100·y/h)` for the top layer and `round(100·(h−y)/h)` for the bottom
  layer, and then one `0x1041` message with `Δ = p* − cur` (sign-flipped for
  kind 1).
  Reverse scroll only changes which layer is used (the kind), not the geometry.
  The game's own code path is identical on the three builds.
  Score integrity: no effect on judgement or scoring (stock option, visual only).

---

## A. Options overlay tabs (R93)

### A.1 Structure (VERIFIED)

- `build_option_rows` (`decomp:src/gamemdx/Game/Sequence/SelectMusic/Component/build_option_rows.cpp:1179-1225`)
  creates one `OptionTab` per `OptionForm` (one form per playing side). The tab is
  the first child added to the form's row grid (`form+0x230` GridPanel) and is
  tagged `"System"`. Its state is filled with six `OptionItem<int>` objects whose
  values are 1..6, plus `page_tab = true`. Tabs 1..5 are basic, arrows, lane,
  judge and assist; tab 6 is the native "return" slot, which the modpack
  repurposes as the Mods tab (see `filter_hook.rs` module docs).
- **Current-tab storage, per form:** `OptionTab+0x1f8` is the raw pointer of a
  `shared_ptr<OptionState<int>>`. The same object is the `Cursor` in
  `decomp:src/gamemdx/include/types/Cursor.h`:

  | off | field |
  |---|---|
  | +0x00 | index, the current slot (0-based) |
  | +0x04 | locked index (shown while +0x18 is set) |
  | +0x08 / +0x0c | step (1) and big step |
  | +0x10 | value, the current item's value = the 1-based tab number |
  | +0x18 | locked (byte); `move_cursor` returns immediately when it is set |
  | +0x19 | wrap (byte) |
  | +0x20 / +0x28 | slots vector begin/end, stride 0x10; slot `+0` → item {`+0` enabled byte, `+4` int value} |

  This is VERIFIED from the `move_cursor` disassembly (reads +0x18, +0x19,
  +0x20, +0x28, writes +0x00 and +0x10) and from `OptionTab::handleInput`
  (reads +0x18, +0x04, +0x00, and the slot count `(end−begin)>>4`).
- The filter callback receives the new current item. `filter_hook`'s
  `tab_selection` is that `shared_ptr<OptionItem<int>>`, and its
  `active_tab = item+4`. This matches the slot item layout above.

### A.2 What a tab change does (VERIFIED)

1. **Input:** `OptionTab::handleInput` (primary slot 4; `0x161a50`;
   decomp `option_hispeed_show_speeds.cpp:71-89`):
   - key 0 (START): when the tab is not on the last slot, `move_cursor(cursor, pos − index + 1)`,
     i.e. +1; on the last slot it plays a sound (`play_sound_effect(…, 0x11)`).
   - `bind_key_pair_callbacks` (`0x1637b0`): key 1 (LEFT) does `move_cursor(−step)`,
     key 2 (RIGHT) does `+step`, and START+LEFT/RIGHT does ±big step.
   - Whenever the position changed, it plays `se_common_move_01` on channel 2.
2. **`move_cursor(Cursor*, int steps)`** (`0x180620`; decomp
   `build_option_rows.cpp:4667`): if the cursor is locked, nothing happens.
   Otherwise it walks |steps| enabled slots in the sign's direction (wrapping
   when +0x19 is set, stopping at the ends otherwise) and writes the index and
   value. It has no other side effects: no callback, no sound, no visuals.
3. **Refresh:** `OptionTab::onUpdate` (primary slot 7; `0x161bf0`) runs every frame:
   `settle_cursor(*(this+0x1f8))` (`0x17fd50`; moves off a disabled slot) →
   `ReactiveAction` at `+0x270` → update → `ReactiveAction` at `+0x208` (the item action) → update.
   `ReactiveAction<T>::update`
   (`decomp:src/gamemdx/include/types/sequence/ReactiveAction.h`) calls the getter
   (the state's current item); if it differs from the cached value (shared_ptr
   compare) or `needs_update` is set, it calls the setter →
   `option_element_item_set` → the element's change callbacks. The tab's change
   callback is `<lambda1>` (`0x169e40`, `names.tsv`:
   `??R<lambda1>@?A0x57052ba8@selectmusic@sequence@@…OptionItem@H…`). This is
   exactly the address the modpack's `tab_filter_fn` AOB resolves to
   (re-verified unique: 20260915 `0x169e40`, 20261124 `0x16add0`, 20250805 `0x154ab0`).
   In stock, `<lambda1>` toggles `<prefix>/tab_title_usr`, binds
   `seop_tab_title_<name>`, binds every `<prefix>/tab_usr/tab<N>_usr/base_usr`
   (`seop_tab_on|on_alt|off[_return]`) and `page_usr` icons, and runs
   `component_set_flag(child, hasTag("Page<v>"))` + the child's slot 5 for every
   non-`System` / non-`Disabled` row, followed by
   `GridPanel::follow_target_offset(true)`. The modpack's detour replaces all of
   this, adds the `mods` tab, and calls `options_scroll::set_active_tab`.
4. `OptionTab::select(bool)` (ISelectable slot 1, `0x161c30`) resets the item
   action (`needs_update = true`). Selecting the tab row therefore re-fires the
   filter for the current tab on the next update, which is harmless.

The visible LEFT/RIGHT walk in the current touch code (`options.rs::tab_jump`
sends `MenuSteps`, at least 100 ms apart) produces one filter pass per
intermediate tab. That is the walk R93 wants to remove.

### A.3 Direct jump: proposed implementation

Add a new executor command (precedent: `LanguageStep`, `ResultTab` in
`actuation.rs`) such as `OptionTabJump { tab: NodeRef, grid: NodeRef, target: u32 }`.
It runs on the game thread wherever the existing `GridSelect` /
`find_nearest_valid` commands run:

1. Validate the tab node: its live primary vtable equals OptionTab's primary
   vtable, and the node is still inside its form's grid. Read
   `st = *(tab+0x1f8)`. Probe `memory::is_readable(st, 0x30)`. Bail out if
   `*(u8*)(st+0x18) != 0` (locked).
2. If the tab row is not the grid's current child, first select it with
   `find_nearest_valid(grid, tab_row_index)` (same frame, before step 3). This
   matches the stock invariant that tabs only change while the tab row has
   focus. Without it, the focused row of the old page gets hidden by the filter.
3. Find the slot `j` whose item value equals `target` and whose item is enabled
   (iterate `+0x20..+0x28`, stride 0x10, item `+0` enabled, `+4` value). Count
   the **enabled** slots between `index (+0)` and `j`. `move_cursor` counts
   enabled slots only, so `steps = j − index` is correct only while every slot
   is enabled, which is true for stock tabs. Call `move_cursor(st, steps)`
   once, with steps going straight across (no wrap needed). Re-read `+0x10`
   and confirm it equals `target`; if not, log once and fall back to the walk.
4. Do not call `tab_filter_fn` or the `filter_hook` detour directly. The tab's
   own `onUpdate` fires it on the next update, through the hooked target, with
   the proper `shared_ptr` argument. `filter_hook` then refreshes `TAB_STRIPS`
   / `active_tab` and `options_scroll::set_active_tab` as usual. Keep the
   existing "press in flight" guard (`menu_requests_idle`): a queued LEFT/RIGHT
   that lands after the jump would move one tab further.
5. Sound (optional): the stock path plays `se_common_move_01`. The jump is
   silent unless we play it ourselves. The existing `MoveSound` command plays
   the wheel's sound, which is a different SE. A small deviation; deriving the
   SE play path is a separate anchor.
6. Fallback (R93 "walk as fallback"): if any anchor below is missing, keep
   today's `MenuSteps` walk.

**Anchors and derivations (all VERIFIED unique on the 3 builds):**

| anchor | 20250805 | 20260915 | 20261124 | derivation |
|---|---|---|---|---|
| `OptionTab::onUpdate` (primary slot 7) | `0x14cd00` | `0x161bf0` | `0x162ba0` | AOB `40 53 48 83 EC 20 48 8B D9 48 8B 89 ?? ?? 00 00 E8 ?? ?? ?? ?? 48 8D 8B ?? ?? 00 00 48 8B 01 FF 10 48 8D 8B ?? ?? 00 00 48 8B 01 48 83 C4 20 5B 48 FF 20` (1 hit each); only xref = primary vtable+0x38 (20250805 vt `0x3550b8`, 20260915 `0x3770e8`, 20261124 `0x3770d8`). Or RTTI primary vtable (COL offset 0, mind §11.2 of `docs/touchscreen_native_research.md`: `find_vtable_by_rtti` currently returns the +0xc8 sub-vtable for OptionTab) |
| state offset `+0x1f8` | same | same | same | disp32 at onUpdate+0x0c (`48 8B 89 F8 01 00 00`); cross-check slot 4 (`handleInput`: 20250805 `0x14cb60`, 20260915 `0x161a50`, 20261124 `0x162a00`) starts `40 53 56 57 48 83 EC 60 48 C7 44 24 30 FE FF FF FF 48 8B FA 48 8B D9 4C 8B 81 F8 01 00 00 41 80 78 18 00 74` (identical on all 3) |
| `settle_cursor` | `0x169060` | `0x17fd50` | `0x181330` | CALL rel32 at onUpdate+0x10 |
| `move_cursor` | `0x16abd0` | `0x180620` | `0x181810` | in `settle_cursor`, the CALL after `BA 01 00 00 00` (and the one after `83 CA FF`); first 0x60 bytes identical on all 3 builds: `48 83 EC 08 80 79 18 00 8B C2 4C 8B C1 0F 85 8D 00 00 00 4C 8B 59 28 …` (cross-check +0x18 / +0x28 / +0x20) |
| `tab_filter_fn` (already in `signatures.rs`) | `0x154ab0` | `0x169e40` | `0x16add0` | existing AOB |

## B. Lane cover (R94)

### B.1 Construction and kind (VERIFIED)

- `GamePlayActor::onInitialize` adds a cover when the lane-cover option
  `opt->getLaneCover()` (Option vt+0x268 → `+0x34`; 0 off, 1 hidden, 2 sudden,
  3 hidden_sudden, per `lane_cover_names` in `build_option_rows.cpp:735`) is 1..3:
  `new CoverActor(owner, laneCover, player, opt->isScrollDirectionOne(), dbl)`
  (`decomp:src/gamemdx/Game/Sequence/Dance/GamePlayActor.cpp:567-569`).
  `isScrollDirectionOne` is vt+0x2f8 → `0x1e03d0` → `*(+0x1c) == 1`, i.e.
  **reverse scroll** (Ghidra).
- `CoverActor` ctor (`0x676a0`; layout `decomp:src/gamemdx/include/types/sequence/dance/CoverActor.h`):
  `+0x88` owner (`*(int*)owner` = player index), `+0x90` **kind**, `+0x94`
  side, `+0x98` double-play flag (also reads the other pad), `+0x99` visible,
  `+0x9a` active, `+0xc8/+0xd0` top layers vector ("hidden_cover_<single|double>"),
  `+0xe8/+0xf0` bottom layers vector ("sudden_cover_<…>"), `+0x108` toggle debounce timer.
  The kind comes from the mode: mode 1 → `kind = reverse`, mode 2 →
  `kind = !reverse`, mode 3 → `kind = 2`. Layers: `kind != 1` creates the top
  layer, `kind != 0` creates the bottom layer.

  | option | normal scroll | reverse scroll |
  |---|---|---|
  | Hidden+ (1) | kind 0: top layer (near the receptors) | kind 1: bottom layer |
  | Sudden+ (2) | kind 1: bottom layer (arrows enter there) | kind 0: top layer |
  | Hidden+Sudden+ (3) | kind 2: both | kind 2: both |

  The geometry depends only on the kind. Reverse scroll is already folded into it.

### B.2 Storage, units, messages (VERIFIED; Ghidra decompile of `0x684e0` and the Option vtable `0x3879c8`)

- **Position storage** is the per-player `ddr::player::Option` (from
  `player_option_or_talent_default(player_handles[*owner], false)`,
  `0x1e93e0`). By kind:

  | kind | getter (vt) | setter (vt) | field | clamp in setter |
  |---|---|---|---|---|
  | 0 (top) | +0x2e0 `getFirstLimitedValue` `0x1e03a0` | +0x188 `setFirstLimitedValue` `0x1e17d0` | `+0x70` | 0..100 |
  | 1 (bottom) | +0x2e8 `0x1e03b0` | +0x190 `0x1e1800` | `+0x74` | 0..100 |
  | 2 (both) | +0x2f0 `0x1e03c0` | +0x198 `0x1e1830` | `+0x78` | 0..50 |

  Getter bodies are `return *(int*)(this+off)` (stub `8B 41 70/74/78 C3`, the
  shape `derive_ddr_sel_option_force` already checks). Option reset defaults:
  10/10/10 (`decomp:src/gamemdx/Game/Work/record_calc_flare_skill.cpp:1722`).
  The only code xrefs to the setters are the vtable entries; `CoverActor` is the
  only caller seen.
- **`onUpdate`** (`0x682a0`, slot 6). It only runs while `active (+0x9a)`.
  For its own pad (and the other pad when `+0x98` is set; pads base
  `0x6f2cf0`, stride 0x498, trigger `+0x934`, repeat `+0x938`):
  - trigger bit 23 (START mirror) → `0x1040` toggle, only if the timer is above
    0.2 s (then the timer resets);
  - else repeat bit 24 (UP mirror) → `0x1041`, data −1;
  - else repeat bit 25 (DOWN mirror) → `0x1041`, data +1.

  It sends these through `node_send_message(this, msg, data, 0)` (`0x2461b0`).
  That call goes to actor slot 3 (`0x21db40`), which calls slot 8
  `onReceiveMessage` once the actor is initialized (`+0x50` bit 8), then
  recurses into the actor's children. The repeat rate is the PadClock's: a
  first step, ~333 ms, ~167 ms, then about every frame-count tick (~33 ms at 60 fps).
  That makes one unit per tick, i.e. 7.2 px if h = 720.
- **`onReceiveMessage`** (`0x684e0`, slot 8):
  - It reads `cur` with the kind's getter first.
  - `0x1040`: toggles `visible (+0x99)` and calls `SetVisible` on every layer.
  - `0x1041`, only while visible: `Δ = (int)data`, negated when kind == 1;
    `v = clamp(cur + Δ, 0, kind==2 ? 50 : 100)`; then the kind's setter(`v`)
    and `place_layers(v, v)`.
  - `0x1043` (stage start): `place_layers(cur, cur)`, sets visible = active = 1,
    plays the layers.

  Effect of the stock buttons: UP always moves the edge up. For kind 0 the value
  goes down, so the top cover gets shorter. For kind 1 the value goes up, so the
  bottom cover grows. For kind 2, DOWN closes both covers toward the centre.
- **Persistence:** the value lives in the player's Option for the whole session,
  so the next stage's `0x1043` restores it. `object_snapshot_from_getters` copies
  `+0x70/+0x74/+0x78` into each stage record's option snapshot
  (`GamePlayActor.cpp:1027`, `ResultSequence.cpp:194`). Whether the e-amusement
  profile save serializes these fields is INFERENCE (likely, since it is the
  same Option object the profile options come from) and not traced here.

### B.3 Drawing: value → canvas y

- `place_layers(p_top, p_bottom)` (`0x68700`) calls the functors `0x68b90` (top
  vector) and `0x68cc0` (bottom vector). Each one gets `(w,h)` from the CLayer
  through vt+0x120 (`afp_layer_get_info` width/height), keeps x (the clip's
  global x from `afp_mc_get_param(…,0x1008)`, +0.5), and sets the position
  through vt+0x38:
  - top: `y = (h·p)/100 + h/2 − h`
  - bottom: `y = h/2 − (h·p)/100 + h`

  (VERIFIED, Ghidra decompile, integer arithmetic.)
- `onInitialize` calls `SetAnchor(3,3)` on each layer, which puts the pivot at
  (w/2, h/2): the layer's centre (VERIFIED,
  `decomp:src/gamemdx/BM2D/BM2D__CLayerBase.cpp:617`). Therefore:
  - **top cover** spans `[y − h/2, y + h/2]`, so its **inner (lower) edge = h·p/100**.
    p = 0 puts it entirely above the screen; p = 100 covers `[0, h]`.
  - **bottom cover**'s **inner (upper) edge = h − h·p/100**. p = 0 puts it
    entirely below; p = 100 covers `[0, h]`.
  - kind 2: both covers, each at p ≤ 50, meet at h/2 when p = 50.
- Coordinate space: INFERENCE (strong). These are pooled
  `movie_clip_layer_pool` CLayers placed in canvas pixels (1280×720). The same
  pool and the same `SetPosition` are used by `ShockEffectActor`, which is
  placed from the `arrow` layout, and the cover's x comes from the `filter`
  layout. `h` is the AFP layer's height, almost certainly the 720 stage height
  (the cover's full-coverage position at p = 100 is centre 360). Read `h` live
  with the layer's vt+0x120 rather than hardcoding it.
- Versus, single and doubles: there is one actor per player. Doubles uses
  `*_double` art, a single actor with `+0x98` set, and P1's Option. The y
  mapping is the same in every layout; only x and width differ.
  `playfield_styling` rescales the cover horizontally only (matrix `a`/`c`),
  so y is untouched.
- Clamping happens in both the handler and the setter (0..100 / 0..50).

### B.4 Proposed implementation (drag → absolute edge)

Absolute positioning via the game's own message path:

1. **Find the actor and the thread.** Add one new detour on
   `CoverActor::onUpdate` (slot 6). Nobody hooks it today; per the
   one-detour rule, put it in a small owner such as `services/lane_cover.rs`,
   or private to touch_controls while that is its only consumer.
   - After calling the original, record `this` per side:
     `side = *(int*)*(this+0x88)`, or `+0x94`.
   - Forget it on slot 5 `onTerminate` (`0x68460`), or when the scene leaves
     GAMEPLAY.
   - Apply any pending per-side target right there. That is the same thread and
     the same point in the frame where the stock UP/DOWN path sends `0x1041`.
   - Do not hold a lock across the call.
2. **Gates:**
   - `+0x9a` active and `+0x99` visible. While the cover is hidden, a drag does
     nothing, like stock UP/DOWN. The two-finger tap stays the START toggle.
   - The drag is on the side's own lane half, or anywhere for the only entered
     human side.
   - Never the multiplayer bot's phantom side.
   - kind (`+0x90`) is in 0..2.
3. **Finger → value.** `y` is the canvas y of the contact; `h` comes from the
   first layer of `+0xc8` (kinds 0 and 2) or `+0xe8` (kind 1) via vt+0x120,
   with a fallback of 720 when it reads ≤ 0.
   - kind 0: `p* = clamp(round(100·y/h), 0, 100)`
   - kind 1: `p* = clamp(round(100·(h − y)/h), 0, 100)`
   - kind 2: `p* = clamp(round(100·min(y, h − y)/h), 0, 50)`, i.e. drag
     whichever cover's edge is nearer.
4. **Apply** with `cur` = the kind's Option field.
   - Either call the getter vt+0x2e0/0x2e8/0x2f0 on the side's Option, or read
     the field offset derived from the getter stub. The modpack already resolves
     `ddr::player::Option` via RTTI and has the side's Option pointer for
     ddr_selection.
   - Then `Δ = p* − cur` (kinds 0 and 2) or `Δ = cur − p*` (kind 1, because
     the handler negates).
   - If `Δ ≠ 0`, call `node_send_message(actor, 0x1041, Δ as isize, 0)`.
   - Zero-getter alternative, if the Option pointer is unavailable: two
     synchronous messages in the same frame, first `−1000` (or `+1000` for
     kind 1) to clamp to 0, then `+p*` (`−p*` for kind 1). The game re-places
     twice but only the final placement is drawn.
   - Apply at most once per frame, latest target wins.
5. Prefer `node_send_message` over calling slot 8 directly: it keeps the
   game's own "initialized / dead" guards. Do not write `+0x70..+0x78` plus
   `place_layers` yourself; that needs more anchors and skips the setter.
6. Keep the swipe UP/DOWN hold only as the fallback when the anchors are missing.

**Anchors (VERIFIED on 3 builds; `onReceiveMessage` is identical, offsets and
vtable slots the same):**

| anchor | 20250805 | 20260915 | 20261124 | derivation |
|---|---|---|---|---|
| `CoverActor` vtable | `0x341998` | `0x361548` | `0x361548` | RTTI `.?AVCoverActor@dance@sequence@@` (single inheritance), slots 4 init / 5 terminate / 6 update / 8 message |
| `CoverActor::onUpdate` | `0x64480` | `0x682a0` | `0x67a70` | slot 6; AOB `40 53 48 83 EC 20 80 B9 9A 00 00 00 00 48 8B D9 0F 84` (1 hit each) |
| `CoverActor::onReceiveMessage` | `0x646c0` | `0x684e0` | `0x67cc0` | slot 8; cross-check `8B 86 90 00 00 00 8B D7 85 C0 74 ?? FF C8 74 ?? FF C8 75 ?? 48 8B 03 48 8B CB FF 90 F0 02 00 00` and `81 ED 40 10 00 00 0F 84` (1 hit each) |
| `node_send_message` | `0x22dae0` | `0x2461b0` | `0x24e950` | CALL rel32 at the end of `45 33 C9 BA 41 10 00 00 48 8B CB 45 8D 41 01 E8` inside onUpdate (1 hit each) |
| `place_layers` (informational) | `0x648e0` | `0x68700` | `0x67ee0` | CALL in onReceiveMessage |
| Option slots | vt+0x188/0x190/0x198, +0x2e0/0x2e8/0x2f0 | same | same | read in onReceiveMessage on all 3 builds; field offsets via getter stubs (+0x70/+0x74/+0x78 verified on 20260915) |
| actor fields | +0x88, +0x90, +0x94, +0x98, +0x99, +0x9a, +0xc8, +0xe8 | same | same | onReceiveMessage / onUpdate bodies identical (Ghidra) |

### B.5 Score integrity

- VERIFIED: `CoverActor` only touches its own layers (visibility and position)
  and the Option's cover value fields. The judge, score and gauge paths are not
  involved. The getters' only xrefs are vtable data, from Option and from other
  vtables that share the folded `return +0x70` body.
- The cover is a stock player option, and moving it mid-song with UP/DOWN is a
  stock feature, so this needs no `score_guard` taint. This matches the existing
  `gameplay_logic.rs` note.
- The value does end up in the stage record's option snapshot, the same as a
  stock-moved cover.

## Risks

- A1. `move_cursor` counts only enabled slots. If any tab item were ever
  disabled, a raw `j − index` would overshoot. Count enabled slots, and confirm
  `+0x10 == target` afterwards.
- A2. Jumping while the focus is on a non-tab row hides the focused row. Always
  select the tab row first (step A.3-2).
- A3. A LEFT/RIGHT/START still in flight lands after the jump. Keep the
  press-in-flight guard.
- A4. Thread: `move_cursor` must not race `OptionTab::onUpdate`. Run it from
  the same executor or thread as `GridSelect`.
- A5. Silent tab change: the stock `se_common_move_01` is not played.
- B1. `h` and the canvas-space INFERENCE: if the layer's parent space or height
  is not 720/canvas, the edge mapping is off by scale. Read `h` live and verify
  the edge visually; see live checks.
- B2. Kind-2 drag semantics (nearest edge) is a design choice; confirm with
  the maintainer.
- B3. The new `CoverActor::onUpdate` detour must be panic-free
  (`catch_unwind`) and very cheap. It runs every frame per side.
- B4. Doubles: one actor, `+0x98` set, and P1's Option. The attribution of a
  drag on the right half must map to that same actor.
- B5. Changing the cover writes the player's Option, which persists for the
  session and probably to the profile. That is stock behaviour.

## Live checks needed

1. Tabs: a tap on tab 5 from tab 1 shows no intermediate tab. Exactly one
   `filter_hook` pass, with `active_tab = 5`. `options_scroll` gets
   `set_active_tab(side, 5)`. The Mods tab (6) works. Check 2-player (each
   form independent) and the fallback when anchors are missing.
2. Tabs: with the focus on a page-2 row, the tap selects the tab row and then
   jumps; no hidden focused row.
3. Cover: log `h` from vt+0x120 for single and double art (expect 720), and
   the layer y after `place_layers` (`afp_layer_get_matrix` ty) at p = 0/10/50/100.
   Confirm the edge sits at `h·p/100` (top) or `h − h·p/100` (bottom) in
   canvas space, under the finger.
4. Cover: Hidden+ and Sudden+, normal and reverse; Hidden+Sudden+; versus with
   both sides dragging; doubles; a hidden cover (the drag must be a no-op); the
   bot side excluded.
5. Cover: the dragged position survives to the next stage (`0x1043` restore),
   and after a save the next credit shows the same value (profile persistence
   INFERENCE).
6. Confirm the touch controller thread equals the actor-update thread (one-shot
   thread-id log), or apply only inside the `CoverActor::onUpdate` detour as
   proposed.
