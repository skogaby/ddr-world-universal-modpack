# E — Spatial mapping (touch point → UI element) and touch feedback rendering

Research area E of the 2026-12-14 touchscreen-native study. READ-ONLY research.
Addresses are file-relative to `0x180000000` and name their build. `decomp:` =
the decompilation repo (`decomp:src/gamemdx/...` is gamemdx 20260915). Marks:
**VERIFIED** = disassembly / decompile / byte-search I did this session (or a
decomp source line I read, cited); **INFERENCE** = reasoning not yet
cabinet-tested.

---

## Summary

1. **One coordinate space rules all game UI: the logical 1280×720 canvas.** The
   component framework's own visibility test hard-codes it (`view_size` =
   `{1280.0, 720.0}`), every Component writes its layer position in it, the
   libafp layer matrices are in it, and the modpack's `overlay_draw` emits in
   it. Custom resolution never changes it (only the render/output surfaces).
   So the whole problem reduces to **window/client pixels → canvas**, which is
   a pure function of the present policy (16:9 linear; 4:3 SD crop: 960-px
   centre crop; 4:3 letterbox: width fit). The SMX touch code does only the
   linear case today.
2. **The best spatial source is the C++ Component tree, not AFP.**
   `sequence::Component` is a rectangle tree: local position `+0x88/+0x90`
   (doubles), size `+0xA0/+0xA8`, parent `+0x60`, children vector `+0x68`,
   enable flag `+0xB8`, "currently visible and in view" flag `+0xB9`.
   `world_pos()` (sum of local positions up the parent chain) is the canvas
   top-left; the framework's own `in_view()` treats `[world_pos,
   world_pos+size]` as the element rect. Every Component `onUpdate` pushes
   `world_pos` (or world_pos + size/2) into its BM2D layer with
   `afp_layer_set_position` **each frame** (BaseButton, MusicCard, option rows,
   FolderCard …). The song list is a `GridPanel` of `MusicCard` Components laid
   out by C++ (there is no authored `music_card_scroll_root` scroller in
   World). `world_pos`, `in_view` and `update_visibility` have AOBs that
   are unique on 20250805 / 20260915 / 20261124 (byte-searched).
3. **libafp exposes exact runtime bounds by name, through exports only.**
   `afp_mc_get_param(mc, 0x1025 OWN_RECT)` (bounds in the clip's own space) +
   `afp_mc_get_param(mc, 0x100F GLOBAL_MATRIX)` (2×3 affine including the
   layer's root/placement matrix) give the canvas quad of any named clip
   (`afp_layer_mc_refer(layer, "x_usr")`). gamemdx itself uses OWN_RECT /
   GLOBAL_POSITION for layout (results windows, league status, life gauge),
   so these getters are battle-tested. **This is the right backbone for
   non-Component (Actor/AFP-only) screens.**
4. **The libafp point hit-tester exists, is version-matched to the prior doc,
   but is internal.** The Ghidra `libafp-win64.dll` is AFP `2.13.7t1`; the
   recursive hit-test `FUN_1800f06c0` and the topmost walker `FUN_18001bf10`
   are at exactly the prior doc's addresses. It takes **integer canvas
   pixels**, depends on a libafp "current layer" global the caller must set,
   returns the deepest MovieClip node, and does triangle-accurate tests via
   libafputils' `check_in_shape`. Usable as a dev "what's under my finger"
   inspector; risky as the production backbone (non-exported, needs 2–3
   internal derivations, and **the dev cabinet currently runs a
   non-original 1.8 MB `libafp-win64.dll`** in which the walker AOB does not
   exist — see Q3).
5. **The authored UI movies can never self-actuate.** Scanned every
   `data/arc/bm2d/*.arc` in place with bemaniutils' AFP parser: **504 arcs,
   3,365 AFP movies, 0 `AP2_DEFINE_BUTTON` tags, 0 mouse/press/release/roll
   clip-event triggers (only `ON_LOAD`, 51,242×), 0 occurrences of
   `onPress`/`onRelease`/`hitTest`/`_xmouse`/`startDrag`/… in any string
   table.** Feeding `afp_layer_set_mouse_status` would do nothing useful.
   Instance names follow a `*_usr` convention (`select01_usr`, `tenkey3_usr`,
   `item_02_usr`), which is what a name-keyed router should key on.
6. **Feedback:** draw in canvas space with `overlay_draw` (topmost
   post-dispatcher append — above everything; or the aux anchor — mid widget
   layer) or reuse-once `ImageWidget`s. The topmost/aux emitters are
   single-consumer today (SMX overlay) — they need to become ordered
   multi-subscriber slots before a second feature can draw there.
7. **Recommendation:** Component rects (S2) for every Component-framework
   screen (song select and its panels, option rows, results windows, entry
   grids); AFP bounds queries on `_usr` names (S3b, exports only) for
   Actor/AFP screens; static rect tables only for "tap anywhere" screens and
   as the degrade path; the internal AFP hit-test (S3a) as a debug inspector
   and for authoring name tables, not as a runtime dependency.

---

## Q1. Coordinate spaces

### 1.1 The logical UI space is 1280×720 (VERIFIED)

| Evidence | Where |
|---|---|
| `ComponentPos view_size(1280.0, 720.0)` used by `Component::in_view` (screen widened by 20 % per side) | decomp:src/gamemdx/Game/planet_names_inits_1.p45.cpp:9; Ghidra 20260915 `0x180468000` reads `00..94 40` / `00..80 86 40` = 1280.0 / 720.0 (VERIFIED read_memory) |
| `screen_graph_setup` (`0x2b670`, 20260915) gives every screen-root layer `v1(1280,720)` except entry 10 (`1280×1280`, the offscreen) and entries 1/3/5/6/7, which get the screen size (`gated_int_read`) — the modpack's `logical_screen` "design family" fakes that to 1280×720 | decomp:src/gamemdx/Game/ScreenGraph/ScreenRoot.cpp:116-169; `docs/custom_resolution.md` §5 |
| `agcs::BM2DGroup` ctx rect: `pos = (0,0)`, `size = screen_w/h` (AFP family → 1280×720); `queueDraw` writes it into the bm2d param block each frame | decomp:src/gamemdx/Game/ScreenGraph/BM2DGroup.cpp:10-70 |
| bm2d projection callback `bm2d_push_screen_matrix` (`0x21b390`, 20260915; slot 11): `M = T(ctx.x−.5, ctx.y−.5)·S(ctx.w/2, −ctx.h/2)·flip × P`, `P` = libafp perspective or `D3DXMatrixOrthoOffCenterRH(0, w, h, 0)` over `get_screen_rect` (`0x21b340`) | decomp:src/gamemdx/Game/bm2d_push_vertices.cpp:673-776; `docs/custom_resolution.md` §5b |
| Command-list 2D context record (tag 0x07) `{canvas_w, canvas_h, ox, oy}`; the game's own first record per layer is `07:14` canvas 1280.0 | `docs/overlay_draw_research.md` (tag 0x07), `.agents/learnings/learnings.md` (stale-chain dump) |

**Where 2D UI projection/viewport is set:** (a) per screen-root canvas size in
`screen_graph_setup`; (b) per-segment tag-0x07 records (`canvas → ndc`:
`ndc = (x/canvas_w + origin/vp_w)·2 − 1`); (c) for AFP content, the bm2d
projection callback above; (d) physical list viewports + present scaler
(`list_viewport_table`, `letterbox_rect_fn`) — the only place render/output
size enters.

`agcs::BM2DGroup::slot0` (the pan/offset setter) has no caller in the game
code outside the debug dialog container (decomp grep) — the BM2D group offset
is `(0,0)` for all game UI (INFERENCE from grep, consistent with
custom_resolution §5b "ctx.x/ctx.y … what the app writes").

### 1.2 Canvas ↔ window/back-buffer mapping (VERIFIED from modpack docs; formulas INFERENCE)

The canvas never changes; the engine scales it to the render surface and the
present chain scales render → output (`docs/custom_resolution.md` §1). Inverse
mapping a client-area point `(cx, cy)` in a `W×H` client:

| Present policy (`custom_resolution::plan`) | canvas from client |
|---|---|
| 16:9 (`PresentPolicy::Stock`; stock HD and every 16:9 custom plan) | `x = cx·1280/W`, `y = cy·720/H` |
| 4:3 `Sd(Crop)` (mode 1 — **also the STOCK SD-cabinet behaviour**, re-selected at every scene transition) | `x = 160 + cx·960/W`, `y = cy·720/H` |
| 4:3 `Sd(Letterbox)` (mode 0, width fit) | `s = W/1280`, `bar = (H − 720·s)/2`, `x = cx/s`, `y = (cy − bar)/s` (reject `y∉[0,720)`) |
| TEST menu | engine asks mode 0 (letterbox) itself |

Plus the windowed/fullscreen client-rect quirk already solved in
`src/mods/smx_hardware/touch.rs::client_to_model` (fullscreen: map via the
monitor rect, because D3D9 leaves the decorated window a caption-height
short). **Gap:** `client_to_model` hard-codes the 16:9 linear case — on an SD
cabinet (stock crop) or the SD letterbox plan, touches land wrong. A shared
`touch_input` service should take the present mode from
`custom_resolution` (plan + `present_mode`) and the machine type.

### 1.3 Spaces inside the canvas

- **Component space** = canvas pixels (doubles), top-left origin, y down
  (VERIFIED: `in_view` compares against `view_size`; `SetPositionP` feeds
  `afp_layer_set_position` with `(int)world_pos`).
- **AFP layer root matrix** = canvas pixels: `afp_layer_set_position` writes
  the translation of the 4×4 at `layer+0x100` (`+0x130/+0x134`), which
  `afp_layer_get_info` returns as a 2×3 at `info+0x1C` (VERIFIED decompile
  of both exports, libafp 2.13.7t1).
- **AFP clip space**: float pixels (not twips) — `pw_get_position` returns
  `node+0xD0/+0xD4` floats that the modpack already consumes as pixels
  (`bm2d_api::mc_get_vec2(0x1000)`); text bounds are scaled from the stream's
  integer units by the `DAT_1801e7bb8` constant inside the text hit-test
  (INFERENCE: 1/20, Flash twips → px, at the parse layer only).
- **3D layers**: perspective projection is built from the stream's stage
  size (1280×720) only when the layer's 3D flag is set (jacket flip). 2D
  bounds/hit-tests ignore it (see Q3/Q7 caveats).

---

## Q2. How UI visuals get a screen position

### 2.1 gamemdx's libafp imports (VERIFIED, Ghidra external locations of `gamemdx_20260915.dll`, ordinals resolved against `libafp-win64.dll` exports)

39 imports: `afp_boot`(3), `afp_shutdown`(4), `afp_system_set_attribute`(6),
`afp_set_policy`(9), `afp_do_render`(15), `afp_render_init`(16),
`afp_render_finish`(17), `afp_do_display`(18), `afp_id_is_valid`(22),
`afp_set_stream_max_nr`(30), `afp_layer_create_with_property`(31),
`afp_layer_get_name`(32), `afp_layer_do_destroy`(33),
`afp_sprite_layer_create`(34), `afp_sprite_layer_create_from_info`(35),
`afp_layer_set_params`(41), `afp_user_id_layer_create`(42),
`afp_layer_play`(43), `afp_layer_set_matrix`(45),
**`afp_layer_set_position`(47)**, `afp_layer_set_mask`(48),
`afp_layer_set_color`(49), `afp_layer_set_acolor`(50),
`afp_layer_set_user_params`(51), `afp_layer_set_priority`(52),
`afp_layer_set_group`(53), `afp_layer_set_attribute`(56),
**`afp_layer_get_info`(71)**, `afp_matrix_set_rotate`(85),
**`afp_layer_mc_refer`(103)**, `afp_mc_refer`(104), **`afp_mc_traversal`(106)**,
`afp_mc_load_movie`(111), `afp_mc_load_bitmap`(112),
`afp_mc_load_bitmap_from_info`(113), `afp_mc_op`(114),
**`afp_mc_get_param`(115)**, `afp_mc_set_param`(116), `afp_mc_mc_list`(122).

Not imported (but exported, resolvable by name as the modpack already does):
`afp_layer_get_matrix`(46), `afp_layer_get_matrix44`(129),
`afp_mc_search`(105), `afp_group_get_layers`(76), `afp_layer_get_id`(73),
`afp_layer_set_mouse_status`(12)/`_wheel`(13)/`_keyboard_status`(14),
`afp_stream_get_info`(70), the `afp_matrix_*` helpers (77–102, incl.
`afp_matrix_mult_point`(80) / `afp_matrix_reversed_mult_point`(81) /
`afp_matrix_inverse`(86)).

### 2.2 Placement pattern (VERIFIED in decomp)

`BM2D::CLayerBase` (vftable slots, decomp:src/gamemdx/include/types/BM2D/CLayerBase.h):
`+0x30 SetPositionP(point*)` and `+0x38 SetPosition(x,y)` → `afp_layer_set_position(layer, {float x, float y})`;
`+0xC0 SetScale` → `afp_mc_set_param(root_clip, 0x1003, …)` for the root clip
and every same-named clip; `+0x40 setRotation` → `afp_layer_set_matrix`;
`+0x50/+0x58 setPivot` → param `0x101B` (anchor). Pool: `gb_6fa5a0_1z[0x400]`,
stride 0x240, layer id at `+0x08`, root clip handle `+0x110`, root clip name
`+0x114` (decomp:src/gamemdx/include/types/BM2D/CLayer.h) — the same pool
`bm2d_api` derives from `bm2d_pool_iter`.

Component-driven layers (each frame, in the Component's `onUpdate`, slot 7):

| Class | Layer position written | Source |
|---|---|---|
| `sequence::BaseButton` | clip at `world_pos + size/2` (centre); scale `size/(330,130)` at create | decomp:src/gamemdx/Game/Sequence/BaseButton.cpp (`0x45a40` createLayer, `0x45ee0` onUpdate) |
| `selectmusic::MusicCard` | `floor(world_pos+0.5) + size/2` (centre) | decomp:src/gamemdx/Game/Sequence/SelectMusic/Component/sequence__selectmusic_4.cpp:560 (`0x15cf00`) |
| option rows | `world_pos` (top-left) | decomp:src/gamemdx/Game/Sequence/SelectMusic/Component/build_option_rows.cpp:2314 |
| FolderCard, FunctionMenuCard, ExtraSaviorHeader, ScrollBar, GalaxyBrave cards, result `WindowActor`, entry `league_status_build`/`show_bottom_clips` | world_pos-driven (grep of `world_pos()` users) | decomp grep |

Nested clips (`*_usr`) **inside** a layer are positioned by the authored
timeline. C++ steers them by frame/label (`afp_mc_op` GOTO/DEEP_GOTO
labels, `afp_mc_get_param 0x1010/0x1012` polling), visibility
(`afp_mc_set_param 0x1007`, 34 literal sites) and "animation off" (`0x101E`,
44 sites); direct nested-position writes are rare (`AFP_PARAM_POSITION` set: 0
literal sites; get: 1). The "scroll" of `choice_usr/scroll_usr` is
`afp_mc_op(…, 0xF04 = GOTO_STOP, frame)` — i.e. **an authored per-frame
position track** (`decomp:src/gamemdx/include/afp_ids.h` names 0xF04
GOTO_STOP; `docs/afp_system.md` §5 calls it "set scroll position"). So
nested positions are only knowable live (AFP bounds) — static tables cannot
follow them.

**Correction to the prior doc:** in World the song list is
`MusicPanel` (402 px wide, centred: `x = area_size.x/2 − 201`) → `GridPanel`
(`+0xC0`) → `MusicCard` children laid out by `layout_grid_panel`; scroll is the
GridPanel's C++ layout (`scroll_range +0x220`, `ScrollBar` fed from it).
`music_card_scroll_root` / `scroll_usr` in
`docs/touchscreen_native_feasibility.md` §7.1 is not a World structure
(decomp:src/gamemdx/Game/Sequence/SelectMusic/Component/MusicPanel.cpp).

### 2.3 libafp exports that yield a runtime rect (VERIFIED decompile of the `afp_mc_get_param` handler table `PTR_FUN_1801caae0[param−0x1000]`, assert names from the handlers; semantics cross-checked with decomp:src/gamemdx/include/afp_ids.h)

`afp_mc_get_param(int mc /*type-4*/, int param, out*)` — sets libafp's
current layer to the clip's owner for the call and restores it after
(`FUN_180006410` / `FUN_180006380`), so it is self-contained.

| Param | Handler (2.13.7t1) | Out | Meaning |
|---|---|---|---|
| `0x1000` | `pw_get_position` `0x18003bec0` | f32[2] | local translation (`node+0xD0/+0xD4`) |
| `0x1003` | `pw_get_scale` | f32[2] | |
| `0x1007` | `pw_get_visible` | u8 | `!(node+0x30 & 0x20000)` |
| `0x1008` | `pw_get_global_position` `0x18003c270` | f32[2] | anchor point through the global matrix (**not "size"** as `bm2d_api::mc_get_param`'s comment says) |
| `0x100E` | `pw_get_matrix` | f32[6] | local affine |
| **`0x100F`** | `pw_get_global_matrix` `0x18003c830` → `FUN_1800d4820` | f32[6] `a,b,c,d,tx,ty` | node chain (`FUN_1800f2330`, walks `node+0x50` parents) × **layer root matrix** (`afp_layer_get_root_matrix_in44` = `FUN_180013410`, reads `cur_layer+0x100`). ⇒ canvas pixels |
| `0x1015`/`0x1016` | `pw_get_width/height` | f32 | bounds size in the parent (**not X/Y** as the `bm2d_api` comment says) |
| `0x1017` | `pw_get_rect` `0x18003cc30` | f32[4] `l,r,t,b` | bounds in the PARENT's space (cached at `node+0x100`, recomputed by `FUN_1800d9540` per frame-stamp) |
| **`0x1025`** | `pw_get_self_rect` `0x18003d790` (mode 0) | f32[4] `l,r,t,b` | bounds in the clip's OWN space (union of children through their matrices; `FUN_1800d9630`) |
| `0x102D` | `pw_get_draw_rect` | f32[4] | self rect mode 1 (skips masks/clip-depth children) in parent space |
| `0x102E` | `pw_get_self_rect` (mode 1) | f32[4] | own space, mode 1 |
| `0x1033` | `pw_get_global_matrix44` | f32[16] | 4×4 incl. 3D |
| `0x1026` | `pw_get_num_children` | u32 | |

**Canvas quad of a named element** = transform the four corners of
`OWN_RECT (0x1025)` by `GLOBAL_MATRIX (0x100F)`; AABB of that is the hit
rect. Precedent: gamemdx reads `OWN_RECT` in every result window
(`WindowActor`, `SkillWindow`, `ExtraSaviorWindow`, …) and `GLOBAL_POSITION`
in `league_status_build` / `LifeGaugeActor` (decomp grep).

Other useful exports: `afp_layer_get_info(layer, buf)` (VERIFIED `0x180014d00`):
`+0x04` attribute word (bit 0 visible; `0x1000` = gamemdx "hidden" bit),
`+0x0C` u16 priority, `+0x0E` u16 group, `+0x10/+0x12` i16 w/h, `+0x1C` f32[6]
root matrix (canvas placement). `afp_group_get_layers(group, out[], n)` lists
live layer ids of a group (z-ordering input). `afp_mc_traversal(mc, how)`
(0 parent, 1 first child, 2 first sibling, 3 next, 4 prev, 5 last sibling,
6/7 next/prev same name — decomp `afp_ids.h`) walks the tree;
`afp_mc_mc_list(root, buf, 0x400, 3, &list)` dumps clip names (gamemdx's
`layer_disp_movie_clip_list`, decomp:src/gamemdx/BM2D/BM2D__CLayer_2.cpp:276).

---

## Q3. libafp hit-test

### 3.1 Identity (VERIFIED)

- Ghidra's `libafp-win64.dll`: `afp_get_version()` returns `"2.13.7t1"`
  (`0x180005dc0`); build paths `afp2.13.7/afp/libcore/*.c`.
- `afp_layer_set_mouse_status` = ordinal 12 @ `0x18001bfe0` — same as prior doc.
- Topmost walker `FUN_18001bf10` and recursive hit-test `FUN_1800f06c0` — same
  addresses as prior doc. `"mouse check 3"` (`0x1801ed950`) is referenced only
  from `FUN_1800f06c0` (+0xee9). `"mouse check 1"` → `FUN_1800f0250` (per-layer
  mouse-focus search), `"mouse check 2"` → `FUN_1800f19b0`.
- **On-disk copies under `$DDR_WORLD_INSTALL/modules`** (shasum, read in place):
  `backup/libafp-win64.dll` (2,579,096 B) and `backup_20260915/libafp-win64.dll`
  (2,579,116 B — byte-identical prefix + 20 trailing bytes) are the original
  Konami 2.13.7t1 (walker AOB found at file offset `0x1b310`). The **active**
  `modules/libafp-win64.dll` is a different 1,843,200-byte DLL that also
  reports `2.13.7t1` but has no `"mouse check 3"` string and no walker AOB —
  almost certainly the decomp project's reimplemented runtime installed on the
  dev cabinet. ⇒ anything internal must degrade cleanly when absent; exports
  are the only surface guaranteed on both. The `install_<build>.sh` scripts
  swap only `ark*` + `gamemdx`, never libafp (INFERENCE: original cabinets run
  one libafp across 20250805…20261124).

### 3.2 Signatures (VERIFIED decompile + disasm)

```
// walker: topmost display object under the CURRENT layer's mouse
node* FUN_18001bf10(node* exclude /*drag target*/);
   cur = *(DAT_180245028);              // libafp "current layer" global
   root = cur+0x1A0; x = (s16)cur+0x4A; y = (s16)cur+0x4C;
   for (n = last sibling via +0x68 …; n; n = n+0x60)   // topmost first
       if (h = HIT(n, x, y, exclude, 1, NULL)) return h;

// recursive point hit-test
node* HIT /*FUN_1800f06c0*/(node* n, int x, int y, node* exclude,
                            u32 flags, list* out /*may be NULL*/);
```

- `flags` bit 0: skip clips with `_visible=false` (`node+0x30 & 0x20000`);
  `node+0x30 & 4` (removed/hidden) always skipped; bit 1: honour placement
  masks (clip-depth `+0x8C`, `+0x38`); bit 2: don't stop at first hit; bit 3:
  internal (treat `n` as the child list). The walker uses `flags = 1`.
- Per node: computes the global matrix (`FUN_1800f2330(node)` × current
  layer's root matrix `FUN_180013410`), pushes it on libafp's global matrix
  stack (`DAT_180245230`, `FUN_180023110` push / `FUN_180023140` pop,
  balanced), then dispatches on the character tag: `0x79` sprite / `0x7B`
  button → recurse; `0x7D` text → `FUN_1800a0b20` (inverse-maps the point,
  rect test); `0x7E` edit text → `FUN_1800a1400`; `0x82` morph → `FUN_180155940`;
  `0x83` image → `FUN_1801a3b50`; `0x84` shape → `FUN_18011a300` (inverse-maps
  the point, then mesh test); default → `"unknown tag … mouse check 3"` log.
- Shape test: libafputils installs `check_in_shape` and answers it with a
  point-in-triangle test over the IFS geo's render params, under the packages'
  lock (decomp:runtime/afputils/src/render/afpu_render.c:836-873 —
  decomp reimplementation documented as matching the original; INFERENCE for
  the original binary). ⇒ triangle-accurate, NOT alpha-accurate (transparent
  texels inside a quad still hit), and colour/alpha transforms are ignored
  (a clip faded to alpha 0 still hits).
- **Return value**: the deepest sprite (MovieClip) node whose subtree holds
  the hit primitive (shape cases return the enclosing sprite `param_1`;
  sprite cases return the recursion's result).
- **Coordinates**: `int x, y` in the space the layer's root matrix maps INTO
  = **canvas pixels** (VERIFIED by construction: the current matrix is
  chain × root, and the primitive tests apply `afp_matrix_reversed_mult_point`
  of it). Not twips, not stage-local.

### 3.3 Name / parent chain of the hit (VERIFIED decompile of `_droptarget` builder `FUN_1800f67e0`, INFERENCE on field semantics)

- `node+0x50` parent node; path builder `FUN_1800dd040(parent, buf, 0x100, '/')`.
- Name: when `node+0x30 & 0x4000000` the instance is named and
  `*(char**)(node+0x70)` is the name; otherwise it is an unnamed
  `instance<n>`.
- `node+0x15C` = the clip's type-4 mc id when one was issued
  (`get_index_from_mc_id` `FUN_180108b40` validates `table[id&0xffff]+0x15C == id`).
- `node+0x8A` depth/level (0 = root), `node+0x08` u16 character/tag kind.

So a router can map "hit → walk parents → first name in the screen's table"
(e.g. `item_03_usr` → slot 3).

### 3.4 Derivation route (VERIFIED patterns, libafp 2.13.7t1)

| Need | Route |
|---|---|
| walker | AOB `48 83 EC 58 49 89 C9 48 8B 05 ?? ?? ?? ?? 48 85 C0 0F 84 ?? ?? ?? ?? 48 8B 90 A0 01 00 00 48 85 D2 44 0F BF 40 4A 0F BF 48 4C` — unique (`0x18001bf10`), sits 0xD0 bytes before the `afp_layer_set_mouse_status` export (a sanity bound) |
| current-layer global `DAT_180245028` | RIP disp32 at walker+10 (`MOV RAX,[rip+disp]`) |
| hit-test `FUN_1800f06c0` | `E8 rel32` at walker+0x82 (→ `0x1800f06c0`, VERIFIED) |
| layer id → layer object | from the export `afp_layer_set_mouse_status`: image-base-relative `MOV R10,[R11+R10*8+0x244fd0]` (layer-object tables per id type 1/2) and `MOVSX R14D,word [R11+R10*2+0x244fe0]` (counts); validate `obj+4 > 0 && obj+0x1C == id` exactly as the export does |

Call protocol (INFERENCE): on the game thread, between frames (frame pump),
save `cur = DAT_180245028`, store the layer object, iterate the root's children
from the top (`+0x68` to the end, then `+0x60`) calling
`HIT(child, x, y, NULL, 1, NULL)`, restore `cur`. Do **not** use
`afp_layer_set_mouse_status` to stage the point: it sets the layer's
mouse-dirty bit `0x40` and the layer's next step would then run its mouse
focus search (harmless given Q5, but needless).

### 3.5 Safety (INFERENCE unless marked)

- libafp core paths here take **no locks** (VERIFIED: no mutex calls in the
  walker / hit-test / get_param paths). They mutate globals: the matrix stack
  (balanced inside the call) and the current-layer/current-id globals (every
  export saves and restores them; the internal hit-test does not — the caller
  must). libafputils' `check_in_shape` takes its host lock (decomp reimpl).
- Must run on the game thread and **never from inside a libafp callback**
  (render-param callbacks, sound callbacks, `afp_do_render`) — reentrancy on
  the matrix stack and current layer. The modpack's frame pump
  (`widget_renderer::run_on_render_thread` / `input_manager::poll`, both from
  the layer-dispatcher detour) is where `bm2d_api` libafp calls already run
  safely.
- Cost: proportional to the layer's display list; one query per touch event
  is fine; per-frame drag hover on a large layer should be bounded (INFERENCE).

### 3.6 Verdict

Correct and powerful, but: not exported; three internal derivations; depends
on the original libafp binary (absent on the dev cabinet today); returns a
node pointer, not a stable id. Use it as an **opt-in diagnostic** ("log the
`_usr` path under each tap") to author name tables quickly, gated on its AOBs
resolving. Production routing should not require it.

---

## Q4. Bounds from C++ state

**Yes, there is a general pattern (VERIFIED):** `sequence::Component` (0xC0
bytes; RTTI `.?AVComponent@sequence@@`, present on all three builds) is a
rect tree in canvas space.

| Offset | Type | Field | Evidence |
|---|---|---|---|
| `+0x60` | `Component*` | parent | `world_pos` disasm (`MOV RCX,[RCX+0x60]`) |
| `+0x68` | `std::vector<Component*>` | children | Component.h, `pass_input_to_children` |
| `+0x88/+0x90/+0x98` | f64 ×3 | **local position** x, y, z (relative to parent) | `world_pos` reads all three; MusicPanel ctor writes x/y |
| `+0x98` | `BM2D::CLayer*` (some classes) | header names a clip here too — **conflict**: `world_pos` copies it as the z double | decomp Component.h ODD note |
| `+0xA0/+0xA8` | f64 | **size** w, h | `in_view` adds them to world_pos; BaseButton scales by them |
| `+0xB8` | bool | enabled (chain-and'ed through parents = `chain_flag` `0x46800`) | Component.cpp |
| `+0xB9` | bool | **last reported visibility = enabled ∧ in_view** | `update_visibility` `0x46ba0` |
| `+0xBA` | bool | initialised | ″ |

- **Rect** = `[world_pos, world_pos + size]` (canvas px). This is exactly the
  framework's `in_view` definition. Visible-now = `+0xB9`.
- `FilterButton` (`docs/filter_scroll_research.md`) is a Component:
  `+0x88/+0x90 base_x/base_y` are its **local** position (the grid layout
  engine rewrites them every frame — `GridPanel` layout), `+0xA0/+0xA8` the
  size (108×26), `+0x60` the parent container. Screen rect = `world_pos()` of
  the button + size. Not screen space by themselves.
- `MusicCard` rects: same; cards entering/leaving the view toggle `+0xB9`
  (they release/load their clip in `rebuildLayers(visible)`).
- VirtualButton (prior doc) is a Component subclass, so its `+0xA0/+0xA8`
  "width/height" are simply Component size; its world rect comes from its
  parent chain like any other.
- **Class test without RTTI walking:** every Component subclass that doesn't
  override slot 5 has `vtbl[5] == update_visibility` (`0x46ba0` is referenced
  from ~70+ vftables in 20260915). RTTI COL → class name gives the semantic
  type (`MusicCard`, `FilterButton`, `OptionItem`, `DifficultyPanel`, …).
- **Tree roots:** not resolved here (area A). A cheap generic capture: detour
  `update_visibility` (it runs per component per frame, recursively from each
  root) and record components with `parent == NULL` per scene — or reach the
  roots from the sequence/View objects area A identifies.

Anchors (byte-searched this session, unique on 20250805_STOCK / 20260915 / 20261124):

| Function | AOB | 20250805 | 20260915 | 20261124 |
|---|---|---|---|---|
| `Component::world_pos` | `40 53 48 83 EC 40 48 8B 81 88 00 00 00 48 8B DA 48 89 02 48 8B 81 90 00 00 00 48 89 42 08 48 8B 81 98 00 00 00 48 8B 49 60 48 89 42 10 48 85 C9` | `0x1800455d0` | `0x1800467a0` | `0x180045800` |
| `Component::in_view` | `48 81 EC 88 00 00 00 48 8B 81 88 00 00 00 0F 29 74 24 70 4C 8B C1 48 89 44 24 20` | `0x1800458c0` | `0x180046a90` | `0x180045af0` |
| `Component::update_visibility` | `48 89 5C 24 08 48 89 74 24 10 57 48 83 EC 20 80 B9 BA 00 00 00 00 48 8B D9 75 ?? C6 81 BA 00 00 00 01 48 8B 49 60` | `0x1800459d0` | `0x180046ba0` | `0x180045c00` |

The `world_pos` AOB embeds `+0x60/+0x88/+0x90/+0x98` and `update_visibility`
embeds `+0xBA/+0x60`, so their uniqueness on all three builds also confirms
those offsets are build-stable. `view_size` derivation: the first
`MOVSD xmm,[rip+disp32]` after the `world_pos` call in `in_view`
(20260915: `0x180046b04` → `0x180468000`); verify it reads 1280.0/720.0.
These belong in `src/core/signatures.rs` + a sweep run before use.

---

## Q5. Do authored UI AFPs contain Button characters / mouse handlers?

**No — VERIFIED exhaustively for the bm2d UI set.** Method: in-memory scan
(nothing extracted to disk, nothing copied into either repo) of every
`$DDR_WORLD_INSTALL/data/arc/bm2d/*.arc` using bemaniutils
(`bemani.format.arc.ARC` → `bemani.format.ifs.IFS` → `bemani.format.afp.swf.SWF`
with each movie's `afp/bsi/<name>`), walking all nested `DefineSprite` tag
lists:

| Metric | Count |
|---|---|
| arcs / AFP movies parsed | 504 / 3,365 (26 movies + 1 IFS failed to parse: 23 generic parser exceptions, 3 `UnicodeDecodeError`) |
| `AP2_DEFINE_BUTTON` (0x7B) tags | **0** |
| PlaceObject clip-event triggers with any mouse bit (`ON_MOUSE_MOVE/DOWN/UP`, `ON_PRESS`, `ON_RELEASE`, `ON_RELEASE_OUTSIDE`, `ON_ROLL_OVER/OUT`) | **0** (all 51,242 triggers are `ON_LOAD` = 0x1) |
| string-table hits for `onPress onRelease onRollOver onRollOut onMouseDown onMouseUp onMouseMove onDragOver onDragOut onReleaseOutside startDrag hitTest _droptarget _xmouse _ymouse useHandCursor` | **0** |
| `DoAction` tags | 29,487 (frame scripts: `stop`, `gotoAndPlay loop`, …) |

Sanity sample (`select_music_side_v3`): 103 strings incl. `aeplib`,
`__Packages.aeplib` (the AE-export AS2 support class), labels
`in/loop/out/end/loop_off`, and C++-addressed instances `select01_usr …
select05_usr`, `item_01_usr … item_05_usr`, `tenkey0_usr … tenkey9_usr`,
`dif_usr`, `score_usr`, `rank_usr`.

Per libafp 2.13.7's own rule (decomp:docs/afp-runtime.md "The mouse and
buttons"), a layer only "hears the mouse" when a clip has a mouse-handler
member, a mouse event action, or a placed button — none exist, so **the AFP
mouse pipeline can never self-actuate DDR UI.** Not scanned: non-bm2d AFP
containers (e.g. `data/arc/custom/background`, movie/AEP data) — irrelevant to
UI actuation.

Useful side-product: the `*_usr` naming convention marks exactly the clips
gamemdx addresses by name — the natural keys for an AFP-bounds router
(Q2.3/Q7).

---

## Q6. Touch feedback rendering

All feedback should be authored in **canvas coordinates** — the same space as
the hit data — and the engine handles resolution and present mode.

| Surface | z placement | Primitives | Rules / gotchas |
|---|---|---|---|
| `overlay_draw` **topmost** (`set_topmost_emitter` + `with_topmost_writer`) | post-dispatcher append to the widget layer's private CommandList ⇒ above ALL game UI, loading art and the mod menu | `RecordWriter`: `set_context_2d(1280,720,0,0)`, `set_shader(default,0)`, `quads_untextured` (`Quad`, D3DCOLOR AARRGGBB per quad), `quads_textured` (`TexQuad` + `set_texture` with an `asset_loader` atlas), `set_vs_const_f` (c48/c49 for a shader SDF ring) | **single consumer today (SMX overlay)** — must become an ordered list (e.g. SMX buttons last) before touch feedback can use it; appends only while the widget layer was composed this frame; bump invariant + soft cap gates; render thread only |
| `overlay_draw` **aux anchor** (`set_aux_anchor`) | mid-walk in the widget layer at a hidden anchor TextWidget's `wrapper_render` ⇒ above earlier widget-layer content, below the owner's later widgets | `emit_overlay_quads` (untextured) | also single-consumer (SMX); identity-gated anchor is load-bearing (learnings 2026-08-25: same list ≠ same z; rasterisation time ≠ display time); anchor dirty byte must be re-armed post-render |
| `ImageWidget` (`agcs::Sprite`) / `TextWidget` (`BmpString`) | render-list nodes in the widget manager (`*scene_mgr+0xB0` = layer-table entry 7); z = registration order / sort key; below topmost appends | textured sprite with x/y/w/h/scale/rotation/colour/UV (`src/widgets/image_widget.rs` layout) | **node pool is finite and `destroy()` never returns nodes** — create the ripple/highlight sprites ONCE and reuse (show/hide/move/scale/alpha); create/mutate on the render thread; never hold a Mutex across `run_on_render_thread` |
| Game-native highlight | the game's own cursor/focus animation | — | free when actuation moves the game's selection (area C/D); best "highlight under finger" for list items |

Recommended feedback set (INFERENCE):
- **Tap ripple:** one textured ring quad (or an SDF ring via a synthesized
  shader program + c48/c49 time/rect), expanding 0→48 px and fading over
  ~250 ms, at the canvas touch point, topmost.
- **Press highlight:** translucent rounded rect at the hit element's canvas
  rect (Component rect or AFP quad AABB) while the contact is down — the SMX
  overlay's pressed-cell idiom (≥150 ms minimum flash).
- **Drag indicator:** for wheel drags, a thin vertical track + thumb, or just
  rely on the list moving (the game's ScrollBar already renders).
- Visual fidelity under SD crop: canvas content outside 160..1120 is cropped
  for everyone, so feedback stays aligned automatically.

Thread pipeline (INFERENCE): WndProc (atomics/lock-free queue only, as
`smx_hardware/touch.rs` does) → frame pump consumer (game thread: map client →
canvas, hit-test via Component reads / libafp exports, pick actuation) →
feedback state in atomics → topmost emitter reads it the same frame.

---

## Q7. Recommendation — spatial backbone per screen category

| Category | Backbone | Why | Cost | Cross-build risk |
|---|---|---|---|---|
| **Component-framework screens** (song select: MusicPanel/GridPanel/MusicCard, Filter/Sort/Folder/Difficulty/Option panels, option rows, SidePanel, TenkeyPanel; result windows; entry grids — every `world_pos` user) | **S2: live Component rects** (`world_pos` + size, `+0xB9` visible), classify by vtable/RTTI | authoritative, exactly what the game renders, animates with layout, gives semantics (which card/button) and the actuation target in one object; zero libafp dependency | low per screen once the tree roots are known (area A) | low: 3 AOBs verified unique on 3 builds; offsets embedded in the patterns |
| Sub-elements inside a Component's clip (e.g. difficulty rows drawn inside one AFP layer, option values, tabs) | **S3b: AFP bounds by name** — `afp_layer_mc_refer(component_layer, "x_usr")` + `0x1025` own rect × `0x100F` global matrix | positions are authored timelines; the game itself queries these params | low; name table per element (from the AFP string tables) | lowest: exports by name; names are authored data |
| **Actor/AFP-only screens** (title, mode/style/language select, caution, stage pass, results summary, thank-you — whichever area C finds are not Component-based) | **S3b** on `*_usr` names; find the layer via `bm2d_api::find_wrapper_by_children` (content-based) | live, handles in/out animations | medium: one name→action table per screen | low (exports); name drift is a data-update risk — log misses once |
| "Tap anywhere to continue" | **S1 static rect** (full canvas or a band) | nothing to locate | trivial | none |
| Degrade path for any controller | S1 table of fallback rects | if an AOB/name misses, keep the screen usable | small | none |
| Authoring / debugging | **S3a internal hit-test** (opt-in, logs the `_usr` path under each tap) | answers "what is under my finger" with masks, z and triangles; speeds up writing S3b tables | medium (3 internal derivations) | high: original libafp only; absent on the dev cabinet's current runtime |

Cross-cutting caveats for every backbone:
- **3D content** (jacket flip, perspective layers): 2D rects/hit-tests ignore
  the projection; acceptable for short flips, wrong for persistently 3D UI
  (INFERENCE — none known in menus).
- **Alpha-faded but `_visible`** clips still report bounds/hits — gate on
  Component `+0xB9`, layer `afp_layer_get_info` attribute bits (`1` visible,
  `0x1000` hidden), clip `0x1007`.
- **z across layers**: when two candidate rects overlap, order by layer group
  then priority (`afp_layer_get_info +0x0E/+0x0C`) or, for Components, prefer
  the deepest/most-recently-opened panel (respect `InputLock` — area D).
- **Two players**: rect → side attribution is a router concern (P1/P2 halves
  of side panels are distinct Components/clips: `side_1p`/`side_2p`,
  `info_1p`/`info_2p`, `tenkey1p`/`tenkey2p`).

---

## Anchors

| Module | Symbol / export | Address (build) | Derivation route | Status |
|---|---|---|---|---|
| gamemdx | `Component::world_pos` | `0x1800455d0` (20250805), `0x1800467a0` (20260915), `0x180045800` (20261124) | AOB (Q4 table) | VERIFIED unique ×3 |
| gamemdx | `Component::in_view` | `0x1800458c0` / `0x180046a90` / `0x180045af0` | AOB (Q4 table) | VERIFIED unique ×3 |
| gamemdx | `Component::update_visibility` (vtbl slot 5) | `0x1800459d0` / `0x180046ba0` / `0x180045c00` | AOB (Q4 table) | VERIFIED unique ×3 |
| gamemdx | `view_size` {1280.0, 720.0} | `0x180468000` (20260915) | first `MOVSD xmm,[rip+d32]` after the world_pos call in `in_view` (+0x74 on 20260915) | VERIFIED value; derivation INFERENCE on other builds |
| gamemdx | `chain_flag` | `0x180046800` (20260915) | `E8` in `update_visibility` (+0x34) | VERIFIED 20260915 |
| gamemdx | RTTI `.?AVComponent@sequence@@`, `BaseButton`, `Button`, `GridPanel` | — | RTTI string → COL → vftable | VERIFIED present ×3 (VirtualButton/VirtualSelectBox seen on 20260915 + 20261124; 20250805 not confirmed — list truncated) |
| gamemdx | `bm2d_push_screen_matrix` (AFP projection cb, slot 11) | `0x18021b390` (20260915) | decomp; modpack `logical_screen` family | VERIFIED exists |
| gamemdx | `get_screen_rect` (slot 12) | `0x18021b340` (20260915) | decomp | decomp-cited |
| gamemdx | `screen_graph_setup` | `0x18002b670` (20260915) | decomp | VERIFIED exists |
| gamemdx | MusicCard::onUpdate / BaseButton::onUpdate | `0x15cf00` / `0x45ee0` (20260915) | decomp | decomp-cited |
| libafp | `afp_mc_get_param` (ord 115) | `0x18003e370` (2.13.7t1) | export by name | VERIFIED |
| libafp | param table `PTR_FUN_1801caae0[0x34]` | `0x1801caae0` | read via the export | VERIFIED |
| libafp | `afp_layer_get_info` (71) / `afp_layer_get_matrix` (46) / `afp_group_get_layers` (76) / `afp_mc_traversal` (106) / `afp_mc_mc_list` (122) / `afp_layer_mc_refer` (103) | `0x180014d00` / `0x1800131d0` / `0x180014e50` / `0x180038b10` / `0x180044040` / `0x180037fa0` | exports by name | VERIFIED |
| libafp | `afp_layer_set_mouse_status` (12) | `0x18001bfe0` | export; also the source of the layer-table RVAs `0x244fd0` (ptr arrays) / `0x244fe0` (counts) via `[R11+R10*8+disp32]` / `[R11+R10*2+disp32]` | VERIFIED |
| libafp | topmost walker | `0x18001bf10` | AOB (Q3.4), unique | VERIFIED |
| libafp | current-layer global | `0x180245028` | walker+10 RIP disp32 | VERIFIED |
| libafp | recursive hit-test | `0x1800f06c0` | walker+0x82 `E8 rel32` | VERIFIED |
| libafp | `afp_layer_get_root_matrix_in44` | `0x180013410` | named by its own log string; called from the hit-test and `pw_get_global_matrix` | VERIFIED |
| libafp | `get_index_from_mc_id` (mc id → node) | `0x180108b40` | from `afp_mc_get_param` first call | VERIFIED |
| libafp | `_droptarget` path builder (name/parent semantics) | `0x1800f67e0` | caller of walker | VERIFIED |
| modpack | client→canvas | `src/mods/smx_hardware/touch.rs::client_to_model` | — | linear 16:9 only (gap) |
| modpack | topmost / aux emitters | `src/services/overlay_draw/mod.rs` | — | single-consumer |

---

## Open questions

1. **Live check of `0x100F`**: confirm on the cabinet that
   `afp_mc_get_param(root_clip, 0x100F)` `tx,ty` equals the position the
   Component wrote with `SetPositionP` (i.e. the global matrix really
   includes the layer root matrix), on both the original and the decomp
   libafp runtime.
2. **Which libafp runs where?** The dev cabinet's active `libafp-win64.dll`
   is not the original. Confirm with the maintainer which runtime real
   cabinets/testers run, and that the replacement implements params
   `0x1025/0x100F/0x1017` identically (decomp docs claim the Bounds family is
   implemented).
3. **Component tree roots per scene** (area A): the cheapest stable route
   (update_visibility parent==NULL capture vs. sequence/View pointers).
4. **Component `+0x98`** is both "z" (copied by `world_pos`) and a
   `BM2D::CLayer*` in some subclasses per the decomp header — confirm which
   classes keep a clip there before reading it as a pointer
   (`memory::is_readable` + vtable check).
5. **Present-mode feed for touch mapping**: expose the effective present mode
   (stock SD crop on machine-type SD, letterbox plan, TEST menu letterbox) from
   `custom_resolution` to the touch service; validate on an SD plan.
6. **Hit-test vs alpha**: DDR fades many clips via colour transforms; decide
   per screen whether `+0xB9`/`0x1007`/layer attributes are enough or whether
   the router must read `0x100A` (global colour) alpha too.
7. **26 AFP movies failed bemaniutils parsing** in the Q5 scan (+1 IFS). A
   byte-level search of those for tag id `0x7B` / trigger flags would close
   the gap (very unlikely to change the verdict).
8. **3D UI**: confirm no menu screen keeps a persistently 3D-flagged layer
   whose 2D rect would be wrong (song-select jacket flip is transient).
