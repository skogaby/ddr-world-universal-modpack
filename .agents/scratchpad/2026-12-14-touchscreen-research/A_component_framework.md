# A — The `sequence::` Component framework and input routing (touchscreen research)

Scope: the generic `sequence::Component` UI framework in `gamemdx.dll` and how pad input
flows through it as `sequence::InputEvent`s. Primary build: **20260915** (the decomp's
build). Every address below is an RVA (file-relative to `0x180000000`) tagged with its
build. Sources: the maintainer's decomp (`decomp:src/gamemdx/...`), Ghidra on the open
programs (20260915 / 20261124 / 20250805_STOCK), and an offline RTTI walk of the
20250805 / 20260224 / 20260721 / 20260825 / 20260915 / 20261027 module files.

Legend: **VERIFIED** = read in the decomp source and/or Ghidra or objdump disassembly.
**INFERENCE** = reasoned from verified facts but not observed directly.

---

## 0. Summary of key findings

1. **Every Component carries a rectangle in 1280×720 logical screen space.**
   `+0x88/+0x90` hold the position relative to the parent, and `+0xa0/+0xa8` hold the size.
   The absolute position is `world_pos()` (`0x467a0 @20260915`, which walks up through
   `parent +0x60`). The framework already does one rect test: `Component::in_view`
   (`0x46a90 @20260915`) checks the absolute rect against the screen (`view_size` = 1280×720
   at `0x468000`) widened by 20% on every side. The decomp header names `+0xa0` "pos", but it is
   really the **size**. Visual components put their AFP clip at `world_pos + size/2` every frame
   (BaseButton, MusicCard, StylePanel/CentreClipComponent, …). So for them the Component rect *is* the
   on-screen rect. There is no point-in-rect test, but one is trivial to add. VERIFIED.
2. **VirtualButton's 10×10 is the Component size field. It is logical layout, not screen
   geometry.** `GridPanel` layout (`layout_items`) and `in_view` read it. VirtualButtons are
   invisible navigation nodes (for example 20×10 units inside a 20×20 GridPanel on the dan
   panel). Their visuals are hand-placed AFP clips that the `onSelect` hover callback relabels.
   You **cannot** hit-test VirtualButtons by their own rect. Hit-test the owning clip instead.
   VERIFIED.
3. **`InputEvent` is not a response map.** It is `{ std::set<int> keys; int player; int
   consumed; bool is_pressed; }` (0x30 bytes). Consumers call
   `input_event_fire_on_key(ev, key, fn)` (`0x460f0 @20260915`, which is `FUN_180044ff0` in the
   prior research). If the key set is exactly `{key}` and `ev.consumed <= 0`, it increments
   `consumed` and runs `fn`, but only when `is_pressed` is true. **Arbitration is "first
   matching handler in traversal order wins."** Traversal runs innermost-first along the focus
   path. The prior research's "slots 0, 1, 2" are **key codes** (START, LEFT, RIGHT). VERIFIED.
4. **The key code space is small and stable.** It is the gamemdx pad-button index:
   0 START, 1 LEFT, 2 RIGHT, 3 UP, 4 DOWN (menu buttons), 9..19 ten-key.
   Edge classes:
   - `code` is the press. For long-press-enabled keys (only START by default) it is the "tap", sent on release.
   - `code+0x20` is the release.
   - `code+0x40` is the long-press start (500 ms for START).
   - `code+0x80` is the long-press end.
   - A two-key set is a chord (only among keys 0..4).

   Auto-repeat re-sends the plain code, throttled by the per-player `InputLock` (0.2 s).
   Sequences also *rewrite* events into virtual codes (`0x0f`, `0x10`, `0x12`).
   The foot-panel arrows (5..8) are **never** dispatched. VERIFIED.
5. **The focus model is "selection = model".** `GridPanel` keeps `cur_index +0x168` and
   `prev_index +0x16c`. `handleInput` (`0x49010 @20260915`) first forwards the event to the
   selected child, then registers its own UP/DOWN/LEFT/RIGHT movers. Moving the selection calls
   `ISelectable::select(true/false)` on the new and old child. That callback has the side
   effects: MusicCard's `select` sets the current song, plays SE and swaps clip labels;
   VirtualButton's `select` fires `onSelect` (hover).
   The game's own external "select child i" entry point is
   `CandidatePicker::find_nearest_valid(grid, i)` (`0x49850 @20260915`). The result
   `WindowActor` uses it directly (`0xc6270 @20260915`).
   "Activate" means sending key 0 (START) to the selected child, or to a specific component's
   `handleInput`. VERIFIED.
6. **The game already synthesizes InputEvents.** `send_key_event(KeyEventArgs{target, key,
   player})` (`0x4e640 @20260915`) builds a game-heap `InputEvent` on the stack, calls
   `target->vtbl[4]`, then destroys the event. It is the dispatcher's own auto-repeat path.
   The entry login screen, the result windows and FilterPanel's "Reset" also build InputEvents
   and call a component's slot 4 directly. TenkeyPanel sends a **dry-run** event
   (`is_pressed=false`) and reads `consumed>0` to ask "would anything handle this key?"
   (`0x1a5d20 @20260915`). Injecting at the dispatcher, or at a component, is a supported
   in-engine pattern. VERIFIED.
7. **Only three sequences own an `InputEventDispatcher`:**
   - `selectmusic::View` (song select)
   - `entry::SelectStyleSequence` (mode select)
   - `dance::BreakTimeSequence` (between-stage option window)

   Several others drive Component trees with hand-built events from direct `pad_states` polling:
   - entry login cards (`EAmEntryWindowActor`)
   - result popup windows (`ResultSequence`, `TotalResultSequence`)
   - result tab GridPanel

   Much else (language window, caution, payment, the result window switcher, gameplay) polls
   `pad_states` directly. VERIFIED (decomp coverage is partial; see §6).
8. **RTTI anchors are present and shaped the same on every supported build.**
   - 88 Component-derived classes on 20250805; 94 on 20260721..20261027 (+Grade*, +LoginCard).
   - The vtable slot indices of Component / InputEventDispatcher / GridPanel / VirtualButton /
     Button / View are identical on 20250805, 20260721, 20260915, 20261027 and 20261124.
   - **Gotcha:** for every MI Component class, the `off=0x28` (ISelectable) COL comes *before*
     the primary COL in `.rdata`. The modpack's `find_vtable_by_rtti` takes the first COL, so it
     would return the **ISelectable sub-vtable**. It needs an `offset == 0` filter.

   VERIFIED.

---

## 1. `sequence::Component`: layout, vtable, tree and per-frame update

Sources: decomp `include/types/sequence/Component.h`, `Game/Sequence/Component.cpp`,
`include/types/sequence/ITag.h`, `include/types/sequence/ISelectable.h`. The ctor is
`0x3d850 @20260915`. I disassembled it in Ghidra and it matches the decomp.

### 1.1 Layout (sizeof 0xC0) — VERIFIED (ctor disasm + decomp)

| Off | Type | Meaning | Evidence |
|---|---|---|---|
| +0x00 | vptr | primary vftable (the ITag base sits at 0) | ctor `0x3d850` |
| +0x08 | `std::set<size_t>` | **ITag tags** (`std::hash<std::string>` of tag names; FNV-1a in VC10). `addTag`/`hasTag`/`removeTag` are in unit `sequence__ITag` (`0x4c550..` @20260915) | ITag.h |
| +0x28 | vptr | **ISelectable** sub-vftable | ctor |
| +0x30 | bool | `selected` (ctor stores word `0x100`, so selected=0, muted=1) | ctor, ISelectable.h |
| +0x31 | bool | `muted`/force-notify (raised around a re-assert of `select`) | ISelectable.h |
| +0x38 | `std::string` | component **name** (for example StylePanel `"main_solo"`; may be empty) | ctor (`+0x50=0xf` cap, `+0x48=0`), decomp |
| +0x60 | `Component*` | **parent** | `world_pos`, `chain_flag` |
| +0x68 | `std::vector<Component*>` | **children** (begin/end/cap at +0x68/+0x70/+0x78) | `addChild`, `delete_children` |
| +0x88 | f64 ×3 | **position (x, y, z) relative to the parent** (the header mislabels these `p88`/`relative_y`/`movie_clip`) | `world_pos 0x467a0`, `in_view 0x46a90` disasm, `layout_items` writes children's +0x88 |
| +0xA0 | f64 ×3 | **size (w, h, d)** (the header calls this `pos`) | `in_view` disasm (`ADDSD xmm, [r8+0xa0]` / `[r8+0xa8]`), `BaseButton::createLayer` scales by `size/330, size/130` |
| +0xB8 | bool | `is_enabled` (own flag; effective = AND up the parent chain) | `chain_flag 0x46800` |
| +0xB9 | bool | `last_visible` = (effectively enabled && `in_view()`) as of the last update | `update_visibility 0x46ba0` |
| +0xBA | bool | `initialized` (first-update latch) | `update_visibility` |

Derived classes start their own members at +0xC0 (or put a second base there, for example
FilterButton's `ISoundPlayable`, IPressable, IAction, IResourceSharing).

### 1.2 Primary vtable slots (20260915; same indices on all builds checked) — VERIFIED

| Slot | +off | Meaning | Base impl |
|---|---|---|---|
| 0 | +0x00 | `ITag::onTagsChanged()`. VirtualButton re-asserts `select(selected)` here | nop `0x26b140` |
| 1 | +0x08 | virtual deleting dtor | `0x3d990` |
| 2 | +0x10 | `setActive(bool effective_enabled)`, called when the AND-chained enable flag flips (`component_set_flag 0x468d0`, `propagate_children 0x46840`) and once on the first update | nop |
| 3 | +0x18 | `rebuildLayers(bool visible)`, called when `enabled && in_view()` flips. **Visual components create/release their AFP clips here**: BaseButton makes its "category" clip on true and releases on false; MusicCard loads its clip after a delay | nop |
| 4 | +0x20 | **`handleInput(InputEvent&)`** | nop |
| 5 | +0x28 | **`update()` = `update_visibility` `0x46ba0`** (shared by nearly every class) | `0x46ba0` |
| 6 | +0x30 | `OnStart()`, called once on the first update | nop |
| 7 | +0x38 | **`onUpdate()`**, called every frame while effectively enabled | nop |
| 8, 9 | +0x40, +0x48 | BaseButton family only: `createLayer()` / `releaseWidgets()` | — |

The ISelectable sub-vtable (at +0x28) has two slots: **0 `isSelectable()`** and
**1 `select(bool)`**. Both are called with `this` = object+0x28.

The ITag/ISelectable helpers from the header are all inline:
- `setSelected(on)` notifies only on a change or while muted.
- `selectQuietly()`.
- `deselectQuietly()`.

### 1.3 Tree building and traversal — VERIFIED

- **`addChild` is inline everywhere:** `children.push_back(c); c->parent = this;`.
  Examples: View::OnStart `0x10b2e0 @20260915` (disasm `0x10c2b7..0x10c2c5`); SelectStyle
  `0xaece0`; GradePreparePanel `0x1553b0`. The out-of-line `vector::push_back` is
  `0x46cc0 @20260915` (this is `FUN_180045c10` in the 20260721 terms of the prior research).
- **Per-frame update:** the owner calls the root's slot 5 once per frame.
  `update_visibility` (`0x46ba0`) runs these steps:
  1. On the first call: `slot2(chain_flag)`, then `slot6`.
  2. If `chain_flag(this)` is set: `slot7`.
  3. Every child's `slot5`, recursively. This happens even when the parent is disabled;
     disabled children skip their own `slot7`.
  4. `vis = chain_flag && in_view()`. If it differs from `+0xb9`, call `slot3(vis)`.
  5. Store `vis` in `+0xb9`.
- Owners call slot 5 like this:
  - `SelectMusicSequence::onUpdate` (`0xfc420 @20260915`) calls `View->slot5`. The View pointer
    is at `SelectMusicSequence+0xb8`.
  - `SelectStyleSequence::onUpdate` calls `slot5` on its dispatcher (`+0xf8`) and root grid (`+0x228`).
  - ResultSequence calls `slot5` on popup windows.
- **Visitors:** `enabled_children()` (`0x469c0`) and `GridPanel::find_child(pred)` (`0x499f0`).
  `select_first_matching_child(c, pred)` (`0x49930`) selects the first selectable child that
  matches `pred`. `max_child_index(c, score)` (`0x49770`). The RTTI's
  `bool(sequence::Component*)` lambdas are predicates for these helpers.
- **Enable/visibility API:** `component_set_flag(c, bool)` (`0x468d0`) is how panels/windows are
  shown and hidden. For example, View's `open_folder_select_window` clears every listed panel
  and enables the folder panel. `chain_flag(c)` (`0x46800`) is "effectively enabled".

---

## 2. Geometry: is there a position/size, where do visuals live, is there a hit-test?

### 2.1 Position and size — VERIFIED

- Every Component has a relative position at `+0x88` and a size at `+0xa0`, in the logical
  **1280×720 view space**. `view_size` is the 16 bytes at `0x468000 @20260915` =
  `(1280.0, 720.0)`, the only xref is `in_view`. `grid_screen_size` (`0x46ede8`) and
  `folder_panel_pos` (`0x4740e8`) = `(1280, 720)` are given as **sizes** to full-screen
  panels.
- `world_pos()` (`0x467a0`) is the recursive sum of `+0x88` up the `+0x60` chain.
  GridPanel's `follow_target_offset` (`0x4bad0`, called from `GridPanel::onUpdate 0x4bd90`)
  re-runs `layout_items` (which writes each child's `+0x88` from the child sizes, spacing and
  margin) and adds an eased scroll offset to every child every frame. So `world_pos()` is the
  **live, animated** on-screen position (the wheel's card positions move as it scrolls).
- Child sizes for clip-backed components come from the clip's own pixel size:
  `ClipPosition::ClipPosition(kind, name)` (`0x46590`) loads the clip once, reads its size via
  layer slot 36 and caches it per (resource, name).

### 2.2 Where the visuals live and how they are tied to the component — VERIFIED

- A component owns BM2D clip(s) (`BM2D::CLayer*`, AFP layers from the 1024-entry pool
  `gb_6fa5a0`), created in slot 3 or slot 6 and repositioned in slot 7. Examples:
  - `BaseButton` (`+0xc0` clip "category" from resource 23, `+0xc8` TextLayer). `createLayer`
    `0x45a40` places it at `world_pos`, scale `size/(330,130)`. `onUpdate` `0x45ee0` re-centres
    it at `world_pos + size/2` every frame.
  - `MusicCard::onUpdate` (`0x15cf00`) does `clip_layer(+0xd0)->SetPositionP(floor(world_pos+0.5) + size/2)`.
  - `entry::StylePanel` (`CentreClipComponent`): `load_clip` + `center_clip` (`0xae7e0`), clip "mode_main".
  - The same pattern appears in FolderCard, FunctionMenuCard, GalaxyBraveCard, the option rows,
    ScrollBar and the result WindowActor (the decomp shows `world_pos()` in 16 files).
- **For these, the Component rect equals the drawn rect** (INFERENCE that holds in general:
  per-clip artwork may extend past or within the nominal size, and layers can be scaled.
  SelectStyle's own `mode_root` movie is scaled by 0.75 and offset by (160, 90) on small-screen
  modes `screen_state_query 0/1`, but the panels' own clips are placed in the unscaled space).
- **VirtualButton / VirtualSelectBox have no visuals.** Their size defaults to `(10,10)`
  (ctors `0x4fe40` / `0x50220`). Their geometry exists only so `layout_items` can lay them out
  and `find_nearest_value_change_index` can navigate among them (for example GradePreparePanel
  `0x1553b0`: a 20×20 GridPanel holding VirtualButtons of 20×10). The visual is a separate,
  hand-placed AFP clip (for example `dan_entrance_precomp_usr/button_challenge`) that the VB's
  `onSelect(bool)` callback relabels `loop_hover`/`loop_idle`. **Treat VB rects as logical, not
  screen space.**

### 2.3 Every reader of the size field (`+0xa0/+0xa8`, including VirtualButton's 10.0) — VERIFIED

- `Component::in_view` `0x46a90`: visibility culling, which drives slot 3. VirtualButton's slot 3
  is a nop, so it has no effect for VBs.
- `layout_items` (`decomp:src/gamemdx/Game/Sequence/layout_items.cpp`, called through
  `follow_target_offset`/`layout_grid_panel` `0x49680`): **grid layout uses each child's size**
  to flow rows and columns and to compute the grid extent. It is the main consumer for VBs
  inside a GridPanel.
- Clip placement in BaseButton / MusicCard / CentreClipComponent and the others (centre and scale).
- `MusicPanel` ctor/relayout (centres itself with `area_size*0.5 - size*0.5`).
- For FilterButton→VB wiring, the prior research saw the host's `+0xa0/+0xa8` (cell size) copied
  into the VB. Those are the same fields: the VB mirrors its host's cell size so grid layout and
  navigation treat it as that cell.

### 2.4 Existing hit-test / bounds concepts — VERIFIED

- `in_view()` is a rect-vs-rect overlap test (screen ± 20%). It is the only rect test in the
  Component framework.
- `find_nearest_value_change_index` (`0x4a5b0`) is a **spatial navigator**. It steps in a
  direction and picks the item whose axis value changes and lies nearest to `ref_axis +0x1f8`
  (the cross-axis coordinate of the previous selection). It is a "nearest neighbour in the next
  row/column" search over child positions. It is not a point query.
- No point-in-rect, `contains` or bounds query exists in the framework. Point hit-testing lives
  only in libafp (see the prior doc §4).
- **A cheap precondition already exists:** `+0xb9 last_visible` tells you a component was
  enabled and on screen last frame.

**Implication:** a touch hit-test can be a recursive walk from a known root. Skip subtrees whose
`chain_flag` is false (or whose `last_visible` is false) and test the point against
`world_pos()..world_pos()+size`. Only the ~1 frame of lag matters, and positions are written by
the owner's `onUpdate`, so read them after the frame's update. Deepest hit wins (children are
drawn above parents: INFERENCE; BM2D z is per-layer priority, not tree order). VBs need an
owner-specific mapping to their clip.

---

## 3. Input routing

### 3.1 Raw pad state into the dispatcher — VERIFIED

```
pads_poll                0x23820 @20260915
  ark_mdx_get_start/left/right/up/down, ark_mdx_get_panel_*, ark_mdx_get_ten_key,
  ark_get_io_eamusement_hold
  -> pad_button_update(pad, button, on, press_ts, release_ts)   (29 buttons per player)
  -> pad_states_commit   0x235d0   (copies rows 0,1 -> committed rows at +0x930/+0xdc8;
                                    settles L/R and U/D opposites; synthesises bits 26/27)
pad_states (PadClock*)   global 0x6f2cf0 @20260915; PlayerPad {hold +0, trg +4, rep +8, rel +0xc, btn[29] +0x10}

InputEventDispatcher::onUpdate (vtable slot 7)   0x4d1d0 @20260915
  per player p: update_pad_hold_times(&states[p])  0x21fc0
     reads pad_states->pads[p].hold.bits (the COMMITTED hold word), per button:
     on/prevOn, held ms (timeGetSystemTime), isLong/prevLong (held >= threshold), latched
     threshold: table_value_or_fallback 0x221f0 -> values_by_key[button] else fallback
```

Pad button indices (`pads_poll`, VERIFIED):

| Index | Button | Dispatched as InputEvent? |
|---|---|---|
| 0 | START | yes (group 1) |
| 1 / 2 | menu LEFT / RIGHT | yes |
| 3 / 4 | menu UP / DOWN | yes |
| 5 / 6 / 7 / 8 | panel LEFT / DOWN / UP / RIGHT | **no** |
| 9..18 | ten-key `keys[0..9]` (digits) | yes (group 2) |
| 19 | ten-key `keys[10]` (`*` per `docs/input_system_research.md`) | yes (group 2) |
| 20 | ten-key `keys[11]` (`#`) | no |
| 21 / 22 / 23 / 24 / 25 | duplicates of RIGHT / LEFT / START / UP / DOWN | no |
| 26 | trg-only: credit/service change while no credits | no |
| 27 | trg-only: START-trigger while free/no credit (card-in) | no |
| 28 | e-amusement button hold | no |

### 3.2 `InputEventDispatcher` layout (0x260, make_shared) — VERIFIED

| Off | Field |
|---|---|
| +0x00..+0xBF | Component base |
| +0xC0 | `bool enabled`. Master gate. View sets it every frame to "stage state == 0 (idle)" (`View::onUpdate 0x10ee30`, disasm `0x10ef72..0x10ef79`) |
| +0xC8 | `std::function<void(InputEvent&)> input_callback` (impl ptr at +0xE0, captured owner at impl+8) |
| +0xE8 | `bool player_enabled[2]`. View: `mode!=1 ? end==p : true`; SelectStyle: both true |
| +0xF0 | `selectmusic::InputLock[2]` (0x60 each) |
| +0x1B0 | `unordered_map<int, PadHoldState>` per player (`f0` = player, `f8` = fallback threshold 200 ms, `values_by_key[0]` = 500 ms) |
| +0x208 | `unordered_map<int,bool> long_press_enabled` (ctor sets key 0 → true only) |

Ctor `0x4cdf0`; `set_callback` `0x4d110`; **`handleInput` (slot 4) `0x4d1a0` = `input_callback(ev)`**.

**Correction to the prior research's "500 ms initial / 200 ms repeat":**
- 500 ms is the **START long-press threshold**.
- 200 ms is the **default hold threshold** after which other keys start auto-repeating.
- The repeat interval is the per-player **InputLock delay, 0.2 s** (`InputLock::InputLock 0x4cc20` stores 0.2).

### 3.3 Event synthesis order in `onUpdate` — VERIFIED

For each player whose `player_enabled[p]` is set, with `enabled` true, the dispatcher handles
**at most one event class per player per frame**: each class sets `found` and skips to the next
player. Group 1 is buttons 0..4.

1. **`code+0x80`**: long-press ended (`prevLong && !isLong`), long-press-enabled keys only.
2. **Chords**: for each pair (i<j) in 0..4, `link_cell_pair` (`0x222f0`): one key freshly
   pressed while the other is held, which latches both. Sends `{i,j}` as one event.
3. **`code+0x40`**: long-press began (`!prevLong && isLong`), any key.
4. **`code`**: press. For non-long-press keys this is the rising edge while not latched.
5. For long-press-enabled keys (START): **`code+0x20`** on every falling edge, **plus `code`
   on the falling edge if not latched**. So a START "press" arrives on *release*, and only if
   it was not a long press.
6. **Auto-repeat**: for non-long-press keys while `isLong`, `run_then_lock`
   (`0x4cce0`) runs `send_key_event{dispatcher, code, p}` unless the player's InputLock is
   locked, then locks it for `delay` (0.2 s).

Steps 1–5 also lock the player's InputLock (`lock_input 0x4cc60`), except `+0x20`.

Then, **only while that player's InputLock is unlocked**, group 2 (keys 9..19) runs the same
classes without chords.

`InputLock` (`.?AVInputLock@selectmusic@sequence@@`, 0x60) is a **time throttle**
(`locked +0x50`, `delay +0x58`, timer `+0x28`, `update 0x4cda0`), not a focus/modality
mechanism. Sequence code also locks it: View's handlers lock `item_of(player)` for 0.5 s after
some actions; `any_of(locked)` suppresses some SEs.

**Oddity (VERIFIED structure, INFERENCE effect):** in song select the dispatcher is both a
child of View (pushed at `0x10c2b7`) and explicitly updated by `View::onUpdate`
(`CALL [RAX+0x28]` at `0x10ef89`). Its slot 5 therefore runs twice per frame. Edge detection is
idempotent the second time. The InputLock timers advance twice, so the 0.2 s throttle is
effectively about 0.1 s there.

### 3.4 Key codes seen by consumers — VERIFIED

| Code | Meaning |
|---|---|
| 0 / 1 / 2 / 3 / 4 | START tap / LEFT / RIGHT / UP / DOWN (press or repeat) |
| 9..19 | ten-key keys[0..10] (press or repeat; TenkeyPanel probes these) |
| +0x20 | release (START by default) |
| +0x40 | long-press begin (START hold ≥500 ms → song-select/BreakTime rewrite it to 0x12 = options) |
| +0x80 | long-press end |
| `{1,2}` chord | View rewrites it to `0x0f` |
| `{3,4}` chord | View and BreakTime rewrite it to `0x10` (close/back) |
| `0x0f / 0x10 / 0x12` | **virtual codes** created by rewriting (`reset_keys`: clear set, `consumed=0`, insert new key). They alias ten-key digits 6/7/9 (INFERENCE: so ten-key digits double as shortcuts) |

View-level handlers in `View::handleInput` (`0x10efa0`) also use `0x0b, 0x0c, 0x0e, 0x11` (ten-key
2/3/5/8: difficulty up/down, style toggle, etc.).

### 3.5 Propagation and arbitration — VERIFIED

- `input_event_fire_on_key(ev, key, fn)` `0x460f0` fires when `keys.size()==1 && keys ∋ key`.
- `input_event_fire_on_key_pair(ev, a, b, fn)` `0x50b20` fires when `size==2`, a and b.
- Both go through `input_event_fire_once` `0x461e0`:
  `if (ev.consumed > 0) return; ++ev.consumed; if (ev.is_pressed) fn();`.
- **The first matching registration consumes the event.** Handlers can also consume without
  acting (`++ev.consumed`). MusicPanel and MusicCard do this while not `input_ready`. This is the
  "busy" swallow.
- **Order is the call order of `handleInput`** (no priority map):
  - **SelectMusic:** dispatcher → `input_callback` → `View::handleInput`. View first rewrites
    chords, then calls `side_panel->slot4`, then `shown_widget(+0x3d0)->slot4`. Only the
    *shown* panel receives input; `open_widget +0x3c0` marks an overlay lock. Then View's own
    fallbacks (difficulty step, style toggle, back) run.
  - **GridPanel::handleInput** `0x49010`: clamp/wrap `cur_index`, `children[cur_index]->slot4(ev)`
    **first**, then `fire_on_key(3, f178)`, `(4, f198)`, `(1, f1b8)`, `(2, step_forward)`. The
    focused leaf gets the first chance. For example a VirtualSelectBox or option row eats LEFT
    and RIGHT before the grid moves.
  - **MusicPanel::handleInput** `0x160c50`: swallows while `!input_ready` (1 s after relayout),
    `apply_set_step`, forwards to its grid (`+0xc0`), and plays the "move" SE if `cur_index` changed.
  - **SelectStyle:** dispatcher → `register_page_callbacks` (`0xb0640`), which implements
    LEFT/RIGHT over the two-row grid (lambda `_Do_call` `0xb3800 @20260915` jumps there,
    VERIFIED). START/decide there is handled by the sequence's own polling (INFERENCE).
  - **BreakTime:** `BreakTimeSequence::register_input` `0x51c70`: `{3,4}`→0x10, option panel
    `+0x78` (if enabled) slot 4, `0x40`→0x12, then 0x10/0x12/0 handlers.

---

## 4. Focus and selection model, and the semantic entry points

### 4.1 Classes — VERIFIED unless marked

| Class | Key facts |
|---|---|
| `ISelectable` (+0x28) | `selected +0x30`, `muted +0x31`; slot 0 `isSelectable()`, slot 1 `select(bool)` |
| `IPressable` | Second base at +0xc0 (FilterCategoryButton, GalaxyBraveCard): `is_pressed +8`, `force_notify +9`, slot 0 `onPressedChanged(bool)`, `togglePressed()` |
| `IAction` (FolderCard +0xc0) | `std::function<void()> action` (impl ptr at FolderCard+0xd8) |
| `ISoundPlayable` (FilterButton +0xc0) | One `bool has_played`; FilterButton +0x188 points at another object's |
| `ReactiveAction<T>` | IUpdateable+IResetable, `set +0x18`, `get +0x38`, `value +0x58`; `update()` calls `set(get())` when the value changes. Used for derived UI state (for example SelectStyle `style_action` binds `root_grid->cur_index` → header bitmap). Not an input path |
| `BaseButton` | Component; clip `+0xc0`, TextLayer `+0xc8`, label `+0xd0`; slot 3 = create/release, slot 7 places, 8/9 create/release |
| `Button` (`0x462b0` ctor) | BaseButton + `std::function<void()> callback +0xf8`. **`handleInput` = `fire_on_key(ev, 0, callback)`** (`0x119e70 @20260915`; `0x45410 @20261124`). `select` `0x46400` sets clip label `loop_select`/`loop` and text colour. Subclasses: EmptyContentCard, FilterCard, FolderHeaderCard, FunctionCard, FunctionMenuCard |
| `GridPanel` (0x240) | `use_y_axis +0xc0`, `columns +0xc4`, spacing `+0xd0`, margin `+0xe8`, `wrap +0x12c`, `scrolls +0x130`, `cur_index +0x168`, `prev_index +0x16c`, dirty `+0x170`, movers `+0x178/+0x198/+0x1b8/+0x1d8` (keys 3/4/1/2), `ref_axis +0x1f8`, current `+0x200` |
| `selectmusic::VirtualButton` (0x148) | `se +0xc0` (string), `enabled_check std::function<bool()> +0xe8`, `onSelect std::function<void(bool)> +0x108`, `onInput std::function<void(InputEvent)> +0x128`. `isSelectable` `0x4ffd0` = `enabled_check()` or true (so GridPanel navigation skips disabled VBs). `select` `0x50200` = `onSelect(on)` (**hover**). `handleInput` `0x4fff0` = if `onInput`: `fire_on_key(ev, 0, { play se; onInput(copy of ev) })` (**activation**) |
| `selectmusic::VirtualSelectBox` | `value +0xc0`, `min +0xc4`, `max +0xc8`, SE name `+0xd0`, `ff8 +0xf8`, `on_change +0x118`. `handleInput` `0x50390`: keys 1/2 step value down/up (clamped, with SE), then `on_change()` if changed. `select` `0x50450` calls both callbacks |
| `MusicCard` | `select(true)` (`0x15d1d0`) → `set_current_song(manager, chart)`, stores levels, signal 7, clip label `change`/`loop`. `handleInput` `0x15c840`: START → `music_card_decide_label` |

**Prior-research corrections (VirtualButton, 20260721):**
- The offsets in `docs/touchscreen_native_feasibility.md` §3.3 for the ISelectable-slot methods
  were read relative to the **+0x28 subobject**. `FUN_18004f9f0` reads `[this+0xd8]` with
  `this` = object+0x28, which is object +0x100 = the impl pointer of `enabled_check`.
  `FUN_18004fc10`'s `[this+0xf8]` is object +0x120 = the impl of **`onSelect`**. That is the
  hover notification, **not the action**. The action is `onInput` at +0x128 (impl +0x140, which
  the prior doc got right). Firing "+0xF8" would only toggle hover art.
- The prior doc's "+0xD0 button name" is inside the `se` string.
- On 20260721, `0x35fe98` is the **primary** vftable and `0x35fee0` is the ISelectable one;
  the doc had them swapped.

VERIFIED by objdump of 20260721 `0x4f9f0`, `0x4fc10` and ctor `0x4f860`.

### 4.2 How selection moves — VERIFIED

- **LEFT/RIGHT/UP/DOWN** reach a GridPanel mover lambda (ctor `0x48cb0`). Depending on
  `use_y_axis`, the axis-aligned direction calls `find_nearest_value_change_index(±1)` (spatial)
  or `step_slot_back` / `step_node_forward` (linear, `step_to_next_selectable_index 0x4a3a0`).
  Either way it ends in **`update_selection` (`0x4b840`)**: wrap-scroll compensation →
  `old->setSelected(false)` → `new->setSelected(true)` → `prev_index = index`.
- **`GridPanel::onUpdate`** (`0x4bd90`) re-lays out, clamps the index, moves off unselectable
  children (`find_nearest_valid`), and after a reset re-asserts `selectQuietly` on the current child.
- Selectability = `isSelectable()` && `is_enabled` (`is_child_selectable 0x4ac50`).

### 4.3 Semantic entry points for a touch layer (VERIFIED code, INFERENCE as recommendations)

| Goal | Entry point | Notes |
|---|---|---|
| **Select child i** (with the game's own SE/animation/model update) | `CandidatePicker::find_nearest_valid(GridPanel*, int i)` `0x49850 @20260915` / `0x48940 @20261124` | Sets `cur_index=i`, falls back outward to the nearest selectable, calls `update_selection` (fires `select()` callbacks: hover art, `set_current_song` …) and caches the current entry. Game precedents: `result_window_actor_move_index 0xc6270`, `select_first_matching_child 0x49930`. **It does not play the panel-level "move" SE.** MusicPanel plays that only around its own `handleInput`, so play it yourself or select via injected LEFT/RIGHT |
| Select by predicate | `select_first_matching_child(c, std::function<bool(Component*)>)` `0x49930` | Needs a game-ABI `tr1::function`. Prefer the index form |
| **Activate the selected element** | Send key 0 to the *owning panel's* `handleInput` (or to the dispatcher). GridPanel forwards it to the selected child | Respects the child's own guards (`input_ready`, enable predicates) |
| **Activate element X directly** | `send_key_event({X, 0, player})` `0x4e640` → `X->slot4` | Button → `callback`; VirtualButton → `se` + `onInput`; MusicCard → decide. **Bypasses View routing and modality.** Validate first (§5.3) |
| Tap = "select then decide" | `find_nearest_valid(grid, i)`, then START to the grid | Matches the button flow except for the move SE and the InputLock |
| Step a VirtualSelectBox / option value | key 1 / 2 to it | Clamped, with SE |
| Is action X currently possible? | Dry-run event (`is_pressed=false`) to the root, then test `consumed>0` (TenkeyPanel precedent `0x1a5d20`) | Mostly side-effect free. MusicPanel's `apply_set_step` runs regardless (INFERENCE: harmless step accumulator, unverified) |
| Song-select commands | `play_sound_effect(select_music_manager->sound, id)` `0xfc8f0` is a **signal bus**, not audio: id → callbacks filed by `add_keyed_callback` `0x51f10` in `View::OnStart` | Ids: 9 open folder window, 0xb open music window, 0xd open difficulty window, 0xe enter difficulty, 8 back, 0x12/0x14/0x16 show option/filter/stage-skip windows, 7 song preview, … (decomp `sequence__selectmusic__View.cpp` `View::OnStart`). Cross-reference for the song-select agent |

---

## 5. Synthetic InputEvents (`send_key_event` and friends)

### 5.1 Game-internal synthesis sites — VERIFIED

| Site | What it does |
|---|---|
| `send_key_event` `0x4e640 @20260915` | `KeyEventArgs{ target* +0, int key +8, int player +0xc }`. Allocates the set head (0x20 bytes, `operator new 0x2792a4`), `consumed=0`, `is_pressed=1`, inserts the key, `target->vtbl[0x20](target,&ev)`, then frees the nodes (`operator delete 0x278ffc`). It is the auto-repeat path |
| `KeySet::KeySet(key, player)` `0x4cbb0` | Out-of-line `InputEvent(key, player)` ctor. Callers: `update_entryflow_eapass_wait 0x89ca0` (login-card GridPanel driven by `pad_states` trg 0/1/2) and `ResultSequence` update `0xbc160` (START trg → `window->slot4(InputEvent(0, side))`) |
| `TotalResultSequence` `0xca1d0` | `ResultWindow::s4(InputEvent(0, player))` on START trg |
| FilterPanel `reset_tagged_children` `0x136a40` | `InputEvent(0, player)` to each child tagged "Reset" |
| TenkeyPanel `send_key_to_grandparent` `0x1a5d20` | Dry-run probe (`is_pressed=false`) |

### 5.2 Injection options

- **(a) At the dispatcher (recommended for "virtual button" semantics):**
  `send_key_event({dispatcher, key, player})`, or `dispatcher->vtbl[4](dispatcher,&ev)`. It
  follows exactly the route a real press takes (rewrites, focus, guards, first-wins).
  - Check `dispatcher.enabled (+0xc0)` and `player_enabled[p] (+0xe8)` first to mirror the gates.
  - It does **not** touch `PadHoldState`, so it creates no repeats, latches or long-press edges,
    and no InputLock is applied.
  - For holds or repeats, re-inject on your own cadence. For long-press semantics send `0x40`
    (then `0x80`) explicitly.
  - For START, the real "tap" code 0 arrives on *release*; injecting 0 directly is equivalent.
- **(b) At a specific component** (`send_key_event({X, key, p})`): targeted (for example tap
  this card or this VB) but it **skips View's routing**. A tap could act on a panel that isn't
  `shown_widget`, or reach through an overlay.
- **(c) Semantic APIs** (§4.3) instead of events, for direct selection.

### 5.3 Risks and rules (INFERENCE from the verified mechanics)

- **Thread:** events dispatch synchronously into game code. Inject only on the game/update
  thread. The safest point is inside an `InputEventDispatcher::onUpdate` (slot 7) detour,
  right after the original. That is one detour on a dedicated target (`0x4d1d0 @20260915`,
  `0x4c860 @20261124`), resolvable as primary-vtable slot 7 from RTTI.
- **Allocator:** the event's `std::set` nodes are created and freed by the game CRT
  (`operator new`/`delete`). Handlers clear and re-insert keys while rewriting. Never build the
  set with the mod heap. Using `send_key_event` avoids the problem. For custom events (chords,
  dry-run) build the VC10 tree with `game_malloc`:
  - Head: `left=parent=right=node`, `color=1`, `isnil=1`.
  - Node: links → head, `key @+0x18`, `color +0x1c`, `isnil +0x1d`.
  - Set object: `+0x08 head`, `+0x10 size`.
  - Free with the game's `free`.
- **Modality:** before component-level injection, validate the target:
  - `chain_flag(X)` and `X->last_visible` are true.
  - Its panel ancestor is View's `shown_widget` (`+0x3d0`) or `side_panel`.
  - `open_widget` (`+0x3c0`) is empty, unless the target is inside it.
  - For GridPanel children, prefer `find_nearest_valid` and then START to the grid.
- **InputLock / debounce:** real presses lock the player for 0.2 s; injected ones do not.
  Add the mod's own rate limit so double-taps don't bypass the game's throttle.
- **Busy swallows:** MusicPanel and MusicCard ignore input for 1 s after a relayout
  (`input_ready`). Injected events hit the same guards (good), but a tap may silently no-op.
  Detect this via `consumed>0` without an effect, or via the dry-run probe.
- **Side attribution:** `player` must be an enabled side (`player_enabled`). In single-player
  only the entered side is enabled in song select.
- **Score safety:** navigation only; nothing here reaches gameplay judgment (BreakTime is
  between stages).

---

## 6. Owning sequences, roots, and coverage

### 6.1 Reaching the root — VERIFIED facts, INFERENCE strategies

| Sequence (RTTI) | Root(s) | How |
|---|---|---|
| `selectmusic::SelectMusicSequence` | `View*` at `+0xb8` (0x4a0-byte View; panels at `+0x400..+0x490` shared_ptrs, `listed_panels +0x3e0`, `shown_widget +0x3d0`, `open_widget +0x3c0`, `input_dispatcher +0xc0`) | decomp `SelectMusicSequence.h`, `View.h` |
| `entry::SelectStyleSequence` | `input_dispatcher +0xf8`, `root_grid +0x228` (GridPanel, 2 rows `+0x238/+0x240` of StylePanels) | decomp `SelectStyleSequence.h` |
| `dance::BreakTimeSequence` | owned Component `+0x80`, option panel `+0x78` | decomp `BreakTimeSequence.h` |
| `result::ResultSequence` / `TotalResultSequence` | popup window queue (IWindow + Component at +8); `WindowActor` tab GridPanel at `+0x78` | decomp |
| entry `EAmEntryWindowActor` | login-card GridPanel at `+0x1a8` (cards "nonlogin", "cardless", "touch") | decomp `league_status_build.cpp` |

Build-independent ways to get a root:

1. **Hook `InputEventDispatcher::onUpdate`** (primary vtable slot 7). `this` is the live
   dispatcher each frame. `this->parent (+0x60)` is View in song select and null elsewhere.
   The owner is the first capture of the callback closure: `*(*(this+0xe0)+8)` for the inline
   tr1 impl (INFERENCE from the SelectStyle closure at `0xaff2f..0xaff59`). This covers all
   three dispatcher screens with one detour and gives a perfect injection point.
2. **RTTI-guided field scan.** From the scene hook's sequence object, scan pointer-aligned
   fields for an object whose `*vptr == View primary vftable` (or GridPanel's), with
   `memory::is_readable` guards. No hardcoded `+0xb8`.
3. Walk from a known root via `children (+0x68)` and identify nodes by primary vptr
   (RTTI-resolved table) and/or `name (+0x38)` / tags.

### 6.2 Who derives from Component — VERIFIED (offline RTTI walk, 20260915: 94 classes)

- **Framework (`sequence`):** Component, BaseButton, Button, GridPanel, InputEventDispatcher,
  BackgroundFrame, MoviePlayerFrame.
- **`entry`:** StylePanel (mode select), LoginCard (absent in 20250805).
- **`selectmusic`:** View, SidePanel, MusicPanel, MusicCard, BlankCard, SpaceCard,
  EmptyContentCard, MusicInfoPanel, DifficultyPanel, FilterPanel, FilterButton,
  FilterCategoryButton, FilterCard, FilterHeader, SortPanel, SortCard, FolderPanel, FolderCard,
  FolderFrame, FolderHeaderCard, FunctionCard, FunctionMenuCard, OptionPanel, OptionForm,
  OptionTab, OptionHispeed, `OptionElement<T>` (20 instantiations), StageSkipPanel, TenkeyPanel,
  RecordPanel, RivalPanel, ClosedPanel, GuideFrame, CenterBackground, ScrollBar, VirtualButton,
  VirtualSelectBox, GalaxyBrave{Background,Card,Header,Icon}, Grade{Card,Panel,PreparePanel},
  ExtraSaviorHeader.
- **`result`:** TabComponent, TabHeader, CalorieTab, GraphTab, LeagueTab, MeasurementTab,
  PlaydataTab, RivalTab, SkillTab, ExtraSaviorWindow, GalaxyBrave{ClearState,FlareState,NewTrial,Unlock}Window,
  GalaxyBraveWindow, GradeMedalWindow, GradeUnlockWindow, RankupWindow, SkillUnlockWindow,
  SkillWindow, UnlockWindow.

### 6.3 Framework usage vs direct polling — VERIFIED (decomp is partial, so not exhaustive)

- **Full framework + dispatcher:** song select (View), mode select (SelectStyle), BreakTime.
- **Component trees fed by hand-built events from `pad_states` polling:** e-amusement login
  cards, result popup windows, the total-result window, result tabs (`WindowActor`, driven by
  `result_windows_pad_input 0xbf570`: trg 1/2 switch window, 3/4 scroll).
- **Direct `pad_states` polling, no Components (decomp files):** LanguageWindowActor,
  PaymentWindowActor, MatchingCautionSequence, HowToPlaySequence, GameOverSequence,
  TalentMeasurement*, ResultSequence's window switching, EntryableAdaptor (demo), CoverActor,
  ControlSpeedActor (gameplay).
- The title, caution and other pre-entry screens weren't seen in the decomp's Component code.
  They are presumably `me::task::actor::Actor` + `pad_states` or ark exports (INFERENCE).

---

## 7. RTTI anchors

TypeDescriptor = name − 0x10. Vftable is resolved from the COL whose **offset field (+4) is 0**
(primary) or 0x28 (ISelectable). All values below are RVAs.

| Class | RTTI name | TD @20260915 | Primary vt / ISelectable vt @20260915 | Key slots @20260915 | Other builds (primary / ISel) |
|---|---|---|---|---|---|
| Component | `.?AVComponent@sequence@@` | `0x481610` | `0x35f2f8` / `0x35f340` (ITag vt `0x35f2e8`) | 5 `0x46ba0` | 20250805 `0x33fc68/0x33fcb0`; 20260721 `0x35f2b8/0x35f300`; 20261027 `0x35f308/0x35f350`; 20261124 `0x35f2f8/0x35f340` (TD `0x482310`) |
| InputEventDispatcher | `.?AVInputEventDispatcher@sequence@@` | `0x482120` | `0x35fe08` / `0x35fe50` | 4 `0x4d1a0`, 7 `0x4d1d0` | 20250805 `0x340778/0x3407c0` (slot 7 `0x4c300`); 20260721 `0x35fdc8/0x35fe10` (`0x4c810`); 20261027 `0x35fe18/0x35fe60` (`0x4d0e0`); 20261124 `0x35fe08/0x35fe50` (`0x4c860`) |
| VirtualButton | `.?AVVirtualButton@selectmusic@sequence@@` | `0x482400` | `0x35fed8` / `0x35ff20` | 4 `0x4fff0`; ISel 0 `0x4ffd0`, 1 `0x50200` | 20250805 `0x351fc8/0x352010` (slot 4 `0x127350`); 20260721 `0x35fe98/0x35fee0`; 20261027 `0x35fee8/0x35ff30`; 20261124 `0x35fed8/0x35ff20` (slot 4 `0x4f620`) |
| VirtualSelectBox | `.?AVVirtualSelectBox@selectmusic@sequence@@` | `0x4823c0` | `0x35ff38` / `0x35ff80` | 4 `0x50390` | 20250805 `0x35c4b8/0x35c500`; 20260721 `0x35fef8/0x35ff40`; 20261027 `0x35ff48/0x35ff90`; 20261124 `0x35ff38/0x35ff80` |
| GridPanel | `.?AVGridPanel@sequence@@` | `0x481ed8` | `0x35fcb8` / `0x35fd00` | 4 `0x49010`, 6 `0x4bd30`, 7 `0x4bd90` | 20250805 `0x340628/0x340670`; 20260721 `0x35fc78/0x35fcc0`; 20261027 `0x35fcc8/0x35fd10`; 20261124 `0x35fcb8/0x35fd00` (4 `0x48100`, 7 `0x4ae80`) |
| Button | `.?AVButton@sequence@@` | `0x481cb0` | `0x35fc08` / `0x35fc60` | 4 `0x119e70`, 7 `0x45ee0` | 20250805 `0x340578/0x3405d0`; 20260721 `0x35fbc8/0x35fc20`; 20261027 `0x35fc18/0x35fc70`; 20261124 `0x35fc08/0x35fc60` (4 `0x45410`) |
| BaseButton | `.?AVBaseButton@sequence@@` | `0x481c80` | `0x35fb88` / `0x35fbe0` | 3 `0x460b0`, 8 `0x45a40` | 20250805 `0x3404f8/0x340550`; 20260721 `0x35fb48/0x35fba0`; 20261027 `0x35fb98/0x35fbf0`; 20261124 `0x35fb88/0x35fbe0` |
| ScrollBar | `.?AVScrollBar@selectmusic@sequence@@` | `0x4ba538` | `0x37e438` / `0x37e480` | 3 `0x190ea0`, 7 `0x190b70` | 20250805 `0x35bc58/0x35bca0`; 20260721 `0x37e3f8/0x37e440`; 20261027 `0x37e488/0x37e4d0`; 20261124 `0x37e428/0x37e470` |
| View | `.?AVView@selectmusic@sequence@@` | `0x4903d8` | `0x36efa8` / `0x36eff0` | 4 `0x10efa0`, 6 `0x10b2e0`, 7 `0x10ee30` | 20250805 `0x34e348/0x34e390`; 20260721 `0x36ef68/0x36efb0`; 20261027 `0x36efb8/0x36f000`; 20261124 `0x36efa8/0x36eff0` (4 `0x10f620`, 7 `0x10f4b0`) |
| StylePanel | `.?AVStylePanel@entry@sequence@@` | `0x4855d8` | `0x367e18` / `0x367e60` | — | 20250805 `0x347d18/0x347d60`; 20260721 `0x367dd8/0x367e20`; 20261027 `0x367e28/0x367e70`; 20261124 `0x367e18/0x367e60` |
| MusicPanel | `.?AVMusicPanel@selectmusic@sequence@@` | — | `0x376d78` / `0x376dc0` | 4 `0x160c50` | 20250805 `0x354da8`; 20260721 `0x376d38`; 20261027 `0x376dc8` |
| MusicCard | `.?AVMusicCard@selectmusic@sequence@@` | — | `0x376888` / `0x3768d0` | 4 `0x15c840`, 7 `0x15cf00`, ISel 1 `0x15d1d0` | 20250805 `0x3548b8`; 20260721 `0x376848`; 20261027 `0x3768d8` |
| LoginCard | `.?AVLoginCard@entry@sequence@@` | — | `0x3665b8` / `0x366600` | — | absent 20250805; 20260721 `0x366578`; 20261027 `0x3665c8` |
| InputLock | `.?AVInputLock@selectmusic@sequence@@` | `0x482158` | `0x35fdf8` (single) | 0 `0x4cda0` | present in all three Ghidra builds |
| ISelectable / ITag / IPressable | `.?AVISelectable@sequence@@` / `.?AVITag@sequence@@` / `.?AVIPressable@sequence@@` | `0x481640` / `0x481670` / `0x482210` | (interfaces) | — | present in 20250805 / 20261124 |

Presence check (Ghidra string search): every RTTI name above exists in
`gamemdx_20250805_STOCK`, `gamemdx_20260915` and `gamemdx_20261124`, except LoginCard
(absent in 20250805, per the offline walk). The vtable slot indices are identical in all of
them; only the function RVAs move.

**Non-virtual helpers, derivable from the vtable anchors** (VERIFIED on 20260915 and 20261124):

| Helper | Derivation | @20260915 | @20261124 |
|---|---|---|---|
| `input_event_fire_on_key` | the rel32 target called **4×** in `GridPanel::handleInput` (slot 4); also the last call in `VirtualButton::handleInput` | `0x460f0` | `0x45100` |
| `find_nearest_valid` | in `GridPanel::onUpdate` (slot 7): the single-use direct call right after `is_child_selectable`. Calls are, in order: `follow_target_offset`, `list_current_clamped` ×2, `is_child_selectable`, **`find_nearest_valid`**, `list_current_clamped`, virtual | `0x49850` | `0x48940` |
| `update_selection` | second-to-last direct call in `find_nearest_valid` | `0x4b840` | — (not resolved; same shape expected) |
| `update_pad_hold_times` | first direct call after the `states[]` lookup in dispatcher slot 7 | `0x21fc0` | `0x214b0` |
| `send_key_event` | reached only through the repeat lambda `_Do_call` (`0x4fc90 @20260915`). Practical route: AOB on its body, which starts by loading `[rcx+0xc]` and `[rcx+8]` (player, key) and then `lea ecx,[r12+0x20]; call operator new` | `0x4e640` | — (not resolved) |
| `KeySet::KeySet` (`InputEvent(key,player)`) | AOB (insert after storing `+0x20` player, `+0x24 = 0`, `+0x28 = 1`) | `0x4cbb0` | — |

The dispatcher's key tables (0..4, 9..0x13, 11 entries) were checked in the 20250805 decompile
in Ghidra (`FUN_18004c300`) and are identical, so the key-code space is stable across all
supported builds.

**Modpack gotcha (VERIFIED):** `src/core/signatures.rs::find_vtable_by_rtti` returns the vtable
of the *first* COL whose TypeDescriptor matches. For InputEventDispatcher on 20260915 the COL at
`0x3ba1b0` (offset 0x28) precedes the primary COL at `0x3ba1d8` (offset 0). The same ordering
appears for VirtualButton, GridPanel, Button and the other MI classes checked. So the helper
would return the ISelectable vtable (2 meaningful slots). A Component-aware variant must select
the COL with `+4 == 0`.

---

## 8. Open questions

1. **Live confirmation of rect fidelity.**
   - Do `world_pos()` + size match the visible card/button bounds on the cabinet (MusicCard,
     FolderCard, SortCard, FilterButton, option rows, StylePanel)?
   - Do any roots sit under a scaled parent layer?
   - How should touch coordinates be mapped to the 1280×720 logical space under the
     custom-resolution mod?
2. **VirtualButton → clip mapping.** For each panel that uses VBs (StageSkipPanel,
   GradePreparePanel, FilterPanel's FilterButton VBs, DifficultyPanel?), which AFP clip/instance
   is the visual? The `onSelect` lambdas name them (for example
   `dan_entrance_precomp_usr/button_challenge`). This feeds the AFP hit-test agent.
3. **SelectStyle decide path.** The dispatcher only handles LEFT/RIGHT (`register_page_callbacks`).
   Where is START handled? (`player_side_entry_decide` from `SelectStyleSequence::onUpdate`
   polling? not traced.)
4. **Dispatcher double update in song select.** Is the effective ~0.1 s repeat throttle real?
   Measure repeat cadence live. It matters if touch "hold to scroll" emulates repeats.
5. **`apply_set_step` side effects** (MusicPanel `+0xe0` ClampedStepper) under a dry-run
   (`is_pressed=false`) probe.
6. **The lambda closure layout for the owner capture.** `*(impl+8)` is inferred from one
   disassembly; confirm on the View lambda (`0x18036f668` impl vtable @20260915) before relying on it.
7. **Coverage of non-decompiled sequences** (title, caution, language, mode-select START, results
   detail). Are any other Component roots or InputEvent producers outside the units listed?
   A full xref sweep of `fire_on_key` (136 call sites) and the KeySet ctor shows no producers
   beyond those in §5.1, but direct `pad_states` consumers are not fully enumerated.
8. **20261124 helper addresses** for `update_selection`, `send_key_event` and `KeySet::KeySet`.
   Expected identical shape; not resolved here.
