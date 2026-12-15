# G — Operator (TEST) menu: tappable rows

Research agent G, 2026-12-15. Read-only RE. The goal: make the rows of the ark TEST menu
directly tappable. A tap on a row moves the menu cursor there; a tap on the focused row is ENTER.

Sources:
- arkmdx decomp: `decomp:src/arkmdx/units/ArkTestModeInstance.cpp`, `ArkTestModePage.cpp`,
  `testModePageDrawIo.cpp`, `testModePageSoundOptions.cpp`, `testModePageClock.cpp`,
  `testModePageItemList.cpp`, `localTestMode.cpp`, `MainError.cpp`, `MainMode.cpp`,
  `testModeValueFile.cpp`.
- gamemdx decomp: `decomp:src/gamemdx/Game/ArkEntryLoader_load_ark_entry_points.cpp`. This file
  holds the host draw callbacks that the ark uses.
- Ghidra (read-only), programs `arkmdxbio2_20260915.dll` and `gamemdx_20260915.dll`. These were
  the only matching programs open.
- Byte and capstone scans of `~/Desktop/Miscellaneous/ddr_modules/arkmdxbio2_{20250805,20260224,20260721,20260915}.dll`
  and `gamemdx_{20250805,20260224,20260721,20260915,20261027}.dll`, read in place.
- The live layout data: `$DDR_WORLD_INSTALL/arkdata/ark/xml/testmodelayout{1..5}.xml`, read
  only. The copies in `UPDATES/20260915` are byte-identical.

Conventions:
- RVAs are file-relative to `0x180000000`, **@arkmdxbio2_20260915** unless tagged otherwise.
- **VERIFIED** means read in the decomp and/or confirmed in the binary (Ghidra or bytes), as
  noted.
- **INFERENCE** means a reasoned guess, to be checked live.

---

## Summary

1. **The rows do not come from a formula. They are data.** Every menu, and every option page's
   rows, is a node in a property tree loaded from `arkdata/ark/xml/testmodelayout<N>.xml`.
   - `N` comes from the cabinet's IO board type (1–4), or is 5 for region `E`.
   - Each row is `<list>/item<i>` with `label`, `align` (left/center), `positionX`, `positionY`
     (s32 **percent of the screen**), an optional `offsetX` (where the value column starts;
     default 30), and `selected/{action,node,name}`.
   - The cursor is `<list>/itemCursor` (s32) and the count is `<list>/itemCount`.
   - The main menu is 19 rows at x = 42 %, y = 12, 14, …, 42, 45, 47 % (layouts 1–4). Layout 5
     drops rows and leaves gaps, so positions **must be read per item**. VERIFIED (XML).
2. **Text goes through gamemdx's ark draw callbacks.**
   - `drawFont(font, text, x%, y%, color)`: (x, y) is the **top-left**, in percent of
     gamemdx's `screen_size`.
   - `drawFontCenter`: measures the text, then calls `drawFont` at the centre minus half the size.
   - Both callbacks are in gamemdx's name→function table. On 20260915 that table is at `0x2e1700`;
     `drawFont` is `0x6c10` and `drawFontCenter` is `0x71b0`, which CALLs `0x6c10`. The table
     sits at a unique position on all five gamemdx builds checked.
   - A single detour on `drawFont` (`set_guide_text`) therefore sees **every** test-menu text,
     with its exact position and colour. VERIFIED.
3. **Cursor semantics (VERIFIED, decomp + binary):**
   - **ENTER** = P1 START, P2 START or SERVICE.
   - **Cursor −1** = P1 UP, P1 LEFT or P2 UP.
   - **Cursor +1** = P1 DOWN, P1 RIGHT, P2 DOWN or TEST.
   - **Value change** on option pages = **P2 LEFT/RIGHT** (edge, plus hold-repeat on the P2 L/R
     levels), or SERVICE for +1.
   - **Bug in the shipped R84 cluster:** it presses P1 LEFT/RIGHT. On every list those keys only
     move the cursor, so **it cannot change a value**.
   - The cursor wraps. Every consumer re-reads `itemCursor` from the tree every frame, so a
     direct tree write redraws correctly. The diff-driven trap seen elsewhere does not apply.
4. **One write is fatal: a disabled main-menu row.** In `ArkTestModeInstance` menus
   (`mainMenu`, `ioCheck`), the per-frame step `activateItem` (`0xf3e0`) skips disabled rows in
   the direction of the press. With no press (delta 0), it loops **forever** if the cursor sits on
   a disabled or missing row. That hangs the game. The disabled rows are:
   - EVENT MODE, unless free play is on and the menu is idle
   - GAME MODE, unless idle
   - `<EX SCORE>`
   - ECOMODE OPTIONS outside region J

   On Instance menus, use stepping (Δ-step) or write only rows that are provably enabled. Pages
   have no skip loop, so writes are safe there.
5. **Detection anchors resolve uniquely on all four arkmdxbio2 builds** (20250805, 20260224,
   20260721, 20260915):
   - the instance (global = `&instance->createFont`, i.e. instance + 0x30)
   - the current page (`testModeState`)
   - the current node (`localTestModeCurrent`)
   - the build-dependent field offsets: the current node `node_1e8`, the page mode, the page
     state and the touch-button tag strings

   20250805 has a different layout: the instance fields move −0x20, the page mode is at +0x110,
   and the mode ids shift. **Identify pages by node name, never by mode id.** The tree API is
   libavs `XCnbrep70000a1/a7/a8/ab/ac` (search / name / type / read / s32-write); the ark calls
   all five.

---

## 1. How a test-mode screen draws its rows

### 1.1 Architecture (VERIFIED, decomp)

`ArkTestModeInstance` (RTTI `.?AVArkTestModeInstance@@`; vtable `0x105258` @20260915) is the
`InterfaceArkMode` that runs while `arkGetCurrentMode() == 4`.

The update and draw methods:
- **`virtual_5` (update, `0x122f0`)** runs each frame:
  1. It lazily creates fonts and sprites (`font_130` = createFont(0,1), the title font;
     `font_138` = createFont(2,1), the item/hint font; sprites
     `buttonUp/Down/Left/Right/Enter`).
  2. It moves the cursor:
     - with no page (mode 0): `activateItem` (`0xf3e0`)
     - for pages whose mode is outside {0x17 ecomode, 0x1b shop name, 0x1e clock, 0x1f virtual
       coin}: `moveCursor` (`0xf2e0`)
  3. It dispatches on the current node's `type`:
     - `"check"`: `localTestModeSwitch(node)` (`0x36bf0`) runs the page's step (vtable[1]).
       When the page finishes, it goes back to `node_1f8` and refreshes.
     - `"menu"`: `resolveSelectedNode` (`0x10fa0`) executes ENTER on the cursor row and
       navigates.
- **`virtual_6` (draw, `0x12710`)**, in order:
  1. a full-screen background (`drawFillRect` 0, 0, 100, 100)
  2. the page's draw (vtable[2], `ArkTestModePage::virtual_2` `0x3d480`)
  3. `virtual_14` (`0xed30`), the menu draw; it acts only when the node type is `"menu"`
  4. on MAIN MENU, the host "menu" object (`menu_240`, vfunc 1)

What the menu draw (`virtual_14`) does:
- It draws the title via `drawItemLabel(title, colorLabel, big font)`.
- `updateItemColors` (`0xfc90`) draws every `item<i>` at its own `positionX/Y`. Alignment comes
  from `align`: `drawFontCenter` for `"center"`, otherwise `drawFont`.
- It draws hints with `drawFontCenter` at x = 50 % and y = 87.5 / 90 / 92.5 / 95 %.
- It sets tag `"UDE"` and draws the touch-button sprites (`drawButtons` `0xfb50`).

Pages (`ArkTestModePage`, RTTI `.?AVArkTestModePage@@`, vtable `0x10d6e8`):
- A page is created by `localTestModeFind` (`0x36a70`). It matches the node's **name** against
  a 28-entry table (`inputCheck` → 1, …, `allFactorySettings` → 40), then calls
  `testModePageCreate(callbacks = &instance->createFont, mode, config = node)`.
- On creation the page puts **`list/itemCursor = itemCount − 1`** (the last row, usually EXIT).
  The lamp check (mode 8) uses `itemCount` instead. A virtual-coin page with save-busy set
  uses 0.
- `ArkTestModePage::virtual_2` dispatches on `page->state` (`+0x191d8`):
  - 0: draws the key sprites, then the mode's draw (v08…v44)
  - 1: saving
  - 2: the save prompt (YES/NO)
  - 3: no modification
  - 4: NOT SET
  - 5: tax-rate step
  - 6: confirm (YES/NO)
  - 7: changed message
  - 8: finished

  Mode 40 (all factory settings) runs `factorySettingsStep` (`0x40810`), which has its own
  state at `+0x48`.

Mode ids (20260224 / 20260721 / 20260915; **20250805 differs**, see §4):

| mode | node name | draw | notes |
|---|---|---|---|
| 1 | inputCheck | v08 | display only; exit = TEST held + SERVICE |
| 7 | sensorCheck | v13 | display only |
| 8 | lampCheck | v14 | list with cursor |
| 9 | mechanismCheck | v15 | `LRE` |
| 10 / 11 | colorCheck / screenCheck | v17 / v16 | display |
| 13 | romCheck | v18 | `E` |
| 14 | icCardCheck | v20 | `E` |
| 19 | soundOptions | v23 | option list |
| 20 | gameOptions | v26 | option list |
| 21 | closingTimeOptions | v27 | option list |
| 22 | coinOptions | v28 (+ v04 step) | hides rows (free play, region) |
| 23 | ecomodeOptions | v29 | **own cursor logic** |
| 24 | networkOptions | v30 | option list with sub-enters |
| 25 / 26 | networkCheck / shopNetworkCheck | v31 / v32 | display |
| 27 | shop name (`shopName`, entered from network options) | v33 | keyboard; **own cursor logic** |
| 29 | bookKeeping | v34 | hard-coded rows (see 1.4) |
| 30 | clock | v35 | **own cursor graph** |
| 31 | virtualCoin | v36 | **own logic**; sub-modes 0x20–0x26 (see 1.4) |
| 39 | systemInformation | v44 | display |
| 40 | allFactorySettings | `factorySettingsStep` | YES/NO dialog |

### 1.2 Coordinate system (VERIFIED, with one INFERENCE)

All ark positions are **percent of the screen**. The gamemdx callbacks (`decomp:src/gamemdx/Game/ArkEntryLoader_load_ark_entry_points.cpp`)
compute `px = screen_size[0] × x / 100` and `py = screen_size[1] × y / 100`:
- `set_guide_text` = `drawFont`
- `place_centered_on_point` = `drawFontCenter`
- `draw_texture_centered` = `drawSprite`, which centres the sprite
- `push_screen_rect_cmd` = `drawFillRect`
- `convert_point_to_screen_percent` = `getDrawFontSize`, which returns the text **size in
  percent**

On 20260915, `screen_count` is at `0x6f308c` and the `screen_size` pointer at `0x6f3090` (read
by `drawFontCenter`).

- `drawFont`'s (x, y) is the text's **top-left**. VERIFIED: `drawFontCenter` (`0x71b0`)
  measures the text through its interface (slot2 set-text, slot4 w, slot5 h) and calls
  `drawFont(x − w/2, y − h/2)`.
- **INFERENCE:** which screen space `screen_size` describes.
  - The modpack's `custom_resolution::debug_ui` doc and `signatures.rs` say these debug lists
    use the **physical back-buffer** block (`screen_w/h` globals). They are not the letterboxed
    1280×720 picture.
  - On a 16:9 output both are the same.
  - On a 4:3 / SD output, the TEST menu's present mode 0 letterboxes the 3D picture. The ark text
    may still span the full back-buffer.
  - **Check live** on a 4:3 output: map the touch → back-buffer px → percent, compare that with
    the E-doc letterbox inverse, and see which one lands on the rows.
- Text size:
  - The item font is createFont kind 2. `select_scale_by_mode(2)` gives 1.0 at 720 lines and
    0.75 × 0.7 on SD screens.
  - The modpack's `debug_ui` detour then multiplies that by `output_h / ref_h ×
    resolution.test_menu_scale`.
  - So **row heights change with config, but positions do not**. Measure the size; do not
    hard-code it (§5.2).

### 1.3 Row geometry per screen type (VERIFIED from XML + decomp)

General rule for the **label rect** of `item<i>`:
- left-aligned: `[x, y, x + w, y + h]` with `x = positionX`, `y = positionY`, and `w, h` from
  `getDrawFontSize(font, label)`
- `align == center`: `[x − w/2, y − h/2, …]`
- Items with an `instances` child draw the same label at several positions
  (`testModeDrawAlignedLabel` `0x3edf0`).

**Value column** (option pages, `selected/action == "value"`):
- drawn at `(positionX + offsetX, positionY)` by `testModeDrawValueItem` (`0x44740`)
- `offsetX` defaults to 30 (`testModeDrawItem` `0x3f410`); the clock's ADJUST CLOCK row uses 22
- the text is `value<N>` / `valueCommon` / the number

**Recommended row band:** x from `positionX − 1` to the end of the value text (or the label
end). For y, use `positionY … positionY + h` and widen it to the midpoint toward the neighbouring
rows of the same column.

| Screen | Rows (layout 1, 20260915 data) | Pitch | Selectable | Notes |
|---|---|---|---|---|
| MAIN MENU (`mainMenu`, Instance) | 19 items at x 42, y 12…42 step 2, EVENT MODE y 45, GAME MODE y 47; `<EX SCORE>` at (52, 45) | 2 % (≈ 14 px at 720) | all except the disabled ones (§2.3); `<EX SCORE>` never | layout 5: 16 items with gaps (no y 20 / 32 / 38) |
| I/O CHECK (`ioCheck`, Instance) | 7 items at x 42, y 12, 14, 18, 20, 22, 26, 30 | irregular | all | EXIT = `action exit` |
| SOUND / GAME / COIN / NETWORK / CLOSING TIME OPTIONS (pages) | e.g. sound: x 30, y 22, 25, 30, 50, 52, 54; game: x 31, y 20–26, 30–34; coin: x 30, y 20, 22, 26–32, 36, 40–44 | 2–3 % | all drawn rows | FACTORY SETTINGS / SAVE AND EXIT / EXIT rows; coin page hides rows (§2.4) |
| ECOMODE OPTIONS | 18 items, `value_list` | — | own cursor rules (`count == 14` special-cased) | write the cursor, or B |
| CLOCK | items 0 SET TIME (38, 20), 1–3 HH / MM / SS (50 / 55 / 60, 20), 4 ADJUST (38, 28, offX 22), 5 SAVE (38, 34), 6 EXIT (38, 36) | — | graph (§2.4) | HH / MM / SS are a horizontal sub-row |
| LAMP CHECK | 17 items in two columns (x 19 / 37 / 55) | 3 % | all | `UDE` |
| BOOKKEEPING | hard-coded: BOOKKEEPING y 30, CLEAR ALL DATA 35, SAVE AND EXIT 45, EXIT 50 (`decomp:…/testModePageDrawIo.cpp` v34) | — | — | not from the XML; use the draw log |
| YES / NO dialogs | YES centre (48, Y), `/` (50, Y), NO (52, Y). Y = 42 (factory question), 50 (factory SURE?), 53 (save prompt, `testModeSavePromptStep` `0x42260`; also the bookkeeping clear) | — | YES is highlighted red when chosen | choose with L/R: UP / LEFT side = YES, DOWN / RIGHT side = NO; ENTER commits |
| Ten-key page (`virtual_45` `0x524a0`) | 11 keys centred at x0 = 78 %, y0 = 21 %. Key w = 7500 / screenW %, h = 7500 / screenH %, gap 200 / screenW % (mainScreenInfo). Layout 7 8 9 / 4 5 6 / 1 2 3 / DEL 0 | — | cursor `+0x191fe` (s8, starts at −1) | reached from page vtable slot 45 (+0x168), called at `0x593b3`, `0x59706` (v42, virtual-coin income log) and `0x5b1f5` (v43, player log). INFERENCE: ID or password entry there |
| INPUT / FOOT PANEL / SCREEN / COLOR / ROM / IC CARD / NETWORK CHECK, SYSTEM INFO | display only | — | none | input / panel check exit = TEST **held** + SERVICE edge (v57 = TEST level `+0x617`, v46 = SERVICE edge `+0x609`) |
| TOUCHPANEL CHECK | the strings exist in arkmdxbio2, but **no DDR layout has the node** | — | — | not reachable on DDR |

Other screen elements:
- **Headers:** the title (font_130) at its node's `title/positionX/Y`, centred, usually (50, 5).
- **Hints:** at (50, 87.5 / 90 / 92.5 / 95). gamemdx rewrites the "TOUCH …" lines to button
  wording inside `drawFont`.
- **Decorative list items** (the virtual-coin sub-menus): they have no `selected/action`. They
  can only be told apart by action, never by position.
- **No scrolling or paging.** Every list draws all its items every frame. Bookkeeping and the
  virtual-coin logs page internally (the L/R hints "PREV/NEXT PAGE").

### 1.4 Native touch buttons

- Sprites `buttonUp/Down/Left/Right/Enter` are drawn **centred** at the percent positions
  (86, 5), (86, 21), (80, 13), (92, 13) and (80, 21).
- `common/testButton/*` overrides exist in the code. **None** of the DDR layouts define them,
  so the defaults apply. VERIFIED (XML).
- A sprite is drawn when its letter appears in a tag string:
  - menus: the instance's tag at `+0x1b8`, always "UDE"
  - pages: `keys` at `+0x148`, which a page sets per state ("UDLR", "UDE", "LRE", "E", "")
- Sprite size = texture px × scale (0.8 SD / 1.0, times the `debug_ui` factor). `getSpriteSize`
  returns percent.
- The DDR hint rewrite says these sprites are inert on MDX: **no code ever sets the touch
  flags**. The instance has `+0x208` up, `+0x209` down, `+0x20c` enter. The page has `+0x191f4`
  prev, `+0x191f6` next, `+0x191f8` P2-left, `+0x191fa` P2-right, `+0x191fc` enter. All are
  zeroed in the constructors and only read, never written (VERIFIED, decomp grep). They are a
  dormant native seam (see §5.6).

---

## 2. The item cursor

### 2.1 Where it lives (VERIFIED)

- Authoritative: **`<current node>/list/itemCursor`** (s32), plus `list/itemCount`.
- `fn_5f20` is `setPropertyValueS32` (`0x5f20`): `property_search`, then type == 6, then the
  libavs s32 write `XCnbrep70000ac(node, 6, value)`. A type mismatch calls `log_body_fatal` and
  then `INT3`.
- The instance caches the values in `+0x210` (cursor) and `+0x214` (count). `moveCursor` /
  `activateItem` **reload both from the tree every update** before applying the delta, then
  write the result back. The menu draw highlights `i == +0x210`.
- Page draws read `itemCursor` from the tree each frame: sound `0x72a10`, game `0x5dd00`, coin
  `0x5c2f0`, ecomode `0x75a50`, clock `0x7bad0` (VERIFIED). The remaining option pages use the
  same `testModeDrawItem` loop shape (INFERENCE).

### 2.2 Inputs (VERIFIED: decomp + MdxHWIO vtable `0xf7c98` @20260915; slot getters disassembled)

| ark use | IO slot (vt off) | MdxHWIO source |
|---|---|---|
| ENTER `v43(p)` | 43 (+0x158) | START edge `+0x60D` / `+0x612` |
| UP `v49(p)` | 49 (+0x188) | UP edge `+0x610` / `+0x615` |
| DOWN `v50(p)` | 50 (+0x190) | DOWN edge `+0x611` / `+0x616` |
| LEFT `v51(p)` | 51 (+0x198) | LEFT edge `+0x60E` / `+0x613` |
| RIGHT `v52(p)` | 52 (+0x1a0) | RIGHT edge `+0x60F` / `+0x614` |
| LEFT / RIGHT level `v62` / `v63(p)` | 62 / 63 | level `+0x61B` / `+0x61C` (P2: `+0x620` / `+0x621`) |
| TEST edge `v44` / SERVICE edge `v46` | 44 / 46 | `+0x608` / `+0x609` |
| TEST level `v57` / SERVICE level `v58` | 57 / 58 | `+0x617` / `+0x618` |

These are the same bytes `input_manager` writes, so its menu producer reaches every consumer
below.

Consumers:
- **Cursor +1** (`ensureIoReady` `0xef80`, and page `testModeKeyIdle` `0x42db0`):
  `DOWN(0) | TEST | RIGHT(0) | DOWN(1)`.
- **Cursor −1** (`ensureIoPrepared` `0xf0d0`, and page `testModePanelIdle` `0x42f00`):
  `UP(0) | LEFT(0) | UP(1)`.
- **ENTER** (`isBusy` `0xf1e0`, and page `testModeCoinIdle` `0x43010`): `SERVICE | START(0) |
  START(1)`.
- **Value +1** (`testModeHeldNextKey` `0x431f0`): `RIGHT(1)` edge, or the `RIGHT(1)` level held
  > 15 polls (then every 3rd), or `SERVICE`.
- **Value −1** (`testModeHeldPreviousKey` `0x432f0`): `LEFT(1)` edge or level-repeat.
- Value items step on these **only while the row is focused** (`active`). They wrap unless
  `not_loop`, and they never step when `fixed`.
- **YES / NO:** `TEST` toggles; `RIGHT(1)` or cursor+1 inputs → NO; `LEFT(1)` or cursor−1
  inputs → YES; ENTER commits (`factorySettingsStep` and the save prompt).
- **On a value row, SERVICE is both ENTER and value +1.** Use **P1 START** for ENTER, never
  SERVICE.

### 2.3 Instance menus (`mainMenu`, `ioCheck`): wrap + skip, and the hang

- `activateItem` (`0xf3e0`, VERIFIED in Ghidra):
  - `delta = (+1 inputs) − (−1 inputs)` is computed **once**.
  - Then it loops: `cursor = (cursor + count + delta) % count`. The step repeats while `item<cursor>` is
    missing, or while its action is `event_mode` without (free play ∧ idle), `game_mode` without
    idle, or `testModeItemEnabled` fails.
  - `testModeItemEnabled` (`0xead0`) fails for `selected/node == ecomodeOptions` when region
    ≠ `J`, and for label `<EX SCORE>`.
- **With delta 0 on a disabled row the loop never ends.** A direct `itemCursor` write onto such a
  row hangs the game thread.
- "idle" is `testModeIsIdle` (`0xe990`): eight internal busy / virtual-coin flags. Free play is
  `testModeValue/coinOptions/freeplay/current`.
- ENTER (`selectedItemPropertyNode` `0x113f0`, run from `resolveSelectedNode` in the same
  update):
  - `enter` → child node
  - `exit` → `node_1f0` (main)
  - `game_mode` / `event_mode` → flag `+0x1a8 = 1`. `virtual_9` (`0x13270`) then saves the
    settings and **leaves the test menu**.
- With the cursor on EVENT MODE (and free play on), P2 LEFT/RIGHT toggles
  `gameOptions/use_ex_score`, the `<EX SCORE>` row.
- `refreshItemList` (`0x11710`) runs on each menu change. It may rewrite labels (`> CLOCK <`, `>
  VIRTUAL COIN <`, …) and force `itemCursor` onto a row the operator must visit (clock unset,
  virtual-coin setup needed).

### 2.4 Pages: no skip loop, with per-page rules (VERIFIED)

- For modes other than 0x17 / 0x1b / 0x1e / 0x1f, the instance's `moveCursor` (`0xf2e0`) does a
  plain wrap with no skip. A direct write persists: the next update reloads it, adds the delta
  (0 when idle) and writes it back.
- **Coin options** `v04` (`0x5bd30`):
  - With free play on, rows 1…count−4 are hidden (only FREE PLAY and the last three show).
  - FREE FIRST PLAY shows only in region JAY; PREMIUM / GALAXY only with the JP MDX key.
  - It moves a hidden cursor off in the direction it came from (it compares against the global
    `testModeCursorTarget_2en`). A write onto a hidden row is corrected, so it cannot hang.
  - Tapping hidden rows is impossible anyway if hit-testing uses only **drawn** rows (§5.2).
- **Clock** `v35` (`0x7bad0`):
  - The cursor graph is 0 → 4 → 5 → 6 on DOWN and the reverse on UP.
  - **On items 1–3 (HH / MM / SS), DOWN / UP change the time** (offset ∓3600 / 60 / 1).
  - P2 LEFT / RIGHT cycle 0..3. Item 6 is skipped while the clock is unset.
  - Δ-stepping here would change the clock; **use a direct write** (the page re-reads and
    re-wraps it).
- **Ecomode** `v29`: has its own rules but reads the tree each frame, so a direct write works.
  INFERENCE: harmless; check live.
- **Sound options**: a cursor change, by write or by step, starts the row's test tone (the diff
  is against a global, so a write is picked up). Expected behaviour.
- **Virtual coin** (mode 31 and sub-modes 0x20 vcOperationSettings, 0x21 schedule, 0x22
  operation menu, 0x23 tax, 0x24 supply, 0x25 / 0x26 logs):
  - The page swaps its own `menuNode` (`+0x1a8`), `virtualCoin` / `virtualCoinCopy`, and mode in
    place. `node_1e8` stays `virtualCoin`.
  - The visible list is page-internal, so leave it to the arrow buttons. It holds money and
    pricing settings.

---

## 3. Detecting the screen and reading its rows at runtime

### 3.1 State chain (VERIFIED)

- **Gate:** `arkGetCurrentMode() == 4` (`services::cabinet::test_menu_active`). The export reads
  `core + 0x11a8`.
- **Instance:** `G_inst` (`0xc478c8`) holds `&instance->createFont`. It is written by
  `virtual_4` (`0x12a20`: `LEA R11,[RBX+0x30]; MOV [G_inst],R11`), so `instance = *G_inst −
  0x30`.
  - **It is never cleared.** It dangles after the menu exits until the next entry.
  - Always require mode 4 **and** `*(void**)instance == ArkTestModeInstance vftable` (RTTI COL
    walk) **and** `memory::is_readable`.
- **Current node:** `instance + node_1e8`, which is `+0x1e8` (20250805: `+0x1c8`). Its `type`
  string is `"menu"` or `"check"`. `property_node_name(node)` gives `mainMenu`, `ioCheck`,
  `soundOptions`, `clock`, …
- **Current page:** `testModeState` (`0xc478c0`), null in Instance menus. Its fields:
  - `+0x130` mode (20250805: `+0x110`)
  - `+0x191d8` state (20250805: `+0x191b8`)
  - `+0x148` keys tag (20260224 / 20260721: `+0x144`; 20250805: `+0xd8` / `+0x124`, see the table)
  - `+0x1a0` config, which is the same node as `node_1e8`
  - `+0x128` callbacks, which is `&instance->createFont`
- `localTestModeCurrent` (`0xc478b8`) is the node of the current page.
- **Tree API (libavs, XCnbrep7 family; the ark imports by ordinal):**
  - `property_search(prop, node, path)` = `XCnbrep70000a1`
  - `property_node_name(node, buf, size)` = `XCnbrep70000a7`
  - `property_node_type(node)` = `XCnbrep70000a8` (6 = s32, 11 = str)
  - `property_node_read(node, type, buf, size)` = `XCnbrep70000ab`
  - s32 write `(node, 6, value)` = `XCnbrep70000ac` (call shape VERIFIED from `0x5f20`:
    RCX node, EDX 6, R8D value)

  `services::avs_layeredfs::avs_resolver` already resolves other `property_*` names per family.
  The same index suffixes appear in its XCnbrep7 and XCgsqzn0 rows (0x90 / 0x91 / 0x94 / 0x9f /
  0xb8), so INFERENCE: these five follow the same rule in the other families.
- **Threading (INFERENCE, check live):**
  - The ark updates and draws the test menu inside its own core update, on the thread that
    builds gamemdx's render command list.
  - `input_manager`'s IO-dispatcher detour runs inside the same ark update. Tree reads and
    writes belong there, pre-original, the same way the override words are handled.
  - Never touch the tree from a background thread.

### 3.2 What is actually drawn (recommended, VERIFIED mechanism)

Detour gamemdx `drawFont` (`set_guide_text`, `0x6c10` @20260915).
- Every ark text reaches it, including those from `drawFontCenter`, with top-left (x, y) in
  percent, the text and an ARGB colour pointer (`{a, r, g, b}` bytes).
- Inside the detour, call the original `getDrawFontSize` (`0x72c0`) on the same holder and text
  first. That is exactly what `drawFontCenter` does before it calls `drawFont`, so the rect is
  exact even at any `test_menu_scale`.
- Record `(text, x, y, w, h, argb)` for this frame.
- Colours @20260915 (`.rdata 0xdd27c…`):

  | colour | bytes (a r g b) | meaning |
  |---|---|---|
  | `unselectedColor` | `ff 80 80 80` | disabled row |
  | (INFERENCE: `colorHint`) | `ff c0 c0 c0` | hint line |
  | `colorLabel` | `ff ff ff ff` | normal row |
  | `colorAlert` | `ff ff 00 00` | the cursor row's label (also a value that differs from factory) |
  | (INFERENCE: `colorOk`) | `ff ff ff 00` | value equal to factory |

- Match a draw record to `item<i>` by exact `(x, y) == (positionX, positionY)` (both are
  `(float)s32`), or by text for the hard-coded rows (bookkeeping, YES / NO).
- Draws to ignore: hint lines (`y >= 85`), the title (font_130), and value texts at `x +
  offsetX`.
- The detour sees the "TOUCH …" texts **before** gamemdx's button-wording rewrite. That is
  harmless, because those are hints.
- The hardware-check and error screens use the same callbacks. Gate on mode 4.

---

## 4. Anchors and cross-build status

All anchors below are byte scans of the files in place. "1 hit" means a unique match.

| # | Anchor (AOB) | yields | 20250805 | 20260224 | 20260721 | 20260915 |
|---|---|---|---|---|---|---|
| A1 | `4C 8D 5B 30 4C 89 1D ?? ?? ?? ??` (`virtual_4`) | `G_inst` (rip+7) | 1 hit @`0x12c44` → `0xc32a88` | `0x12b34` → `0xc477a8` | `0x12b34` → `0xc478c8` | `0x12af4` → `0xc478c8` |
| A2 | `48 8B 05 ?? ?? ?? ?? 33 FF 48 85 C0 74 ?? 8B B8 ?? ?? 00 00 85 FF 74` (`virtual_5`) | `testModeState` (rip+7), page mode off (u32 @+16), then `MOV RDX,[RBX+node_1e8]` follows | `0x12649` → `0xc32a80`, **+0x110**, node `+0x1c8` | `0x12539` → `0xc477a0`, +0x130, `+0x1e8` | `0x12539` → `0xc478c0`, +0x130 | `0x124f9` → `0xc478c0`, +0x130 |
| A3 | `48 3B 0D ?? ?? ?? ?? 48 8B D9 74 ?? E8 ?? ?? ?? ?? 48 89 1D ?? ?? ?? ??` (`localTestModeSwitch`) | `localTestModeCurrent` | `0x34c06` → `0xc32a78` | `0x36756` → `0xc47798` | `0x36756` → `0xc478b8` | `0x36bf6` → `0xc478b8` |
| A4 | `48 89 83 ?? ?? 00 00 ×3, 48 8B CB E8` (`virtual_4`: node_1f0 / 1e8 / 1f8) | node offsets | `1d0/1c8/1d8` | `1f0/1e8/1f8` | same | same |
| A5 | `48 63 81 ?? ?? ?? 00 48 8B D9 83 F8 08 0F 87` (page `virtual_2`) | page state off | `0x191b8` | `0x191d8` | `0x191d8` | `0x191d8` |
| A6 | `48 8B D9 48 8D 15 ?? ?? ?? ?? 48 81 C1 ?? ?? 00 00 E8 … 48 8B 8B ?? ?? 00 00` (2 hits: the instance `drawButtons`, then the page `testModeDrawKeySprites`) | tag off, sprite off | inst `0x198` / `0x140`; page `0x124` / `0xd8` | inst `0x1b8` / `0x160`; page `0x144` / `0xf8` | same as 0224 | inst `0x1b8` / `0x160`; page **`0x148`** / `0xf8` |
| R1 | RTTI `.?AVArkTestModeInstance@@` → COL → vftable | identity check | vt `0xfcd48` | `0x105258` | `0x105248` | `0x105258` |
| R2 | `.?AVArkTestModePage@@` | page identity | `0x104778` | `0x10d698` | `0x10d678` | `0x10d6e8` |
| R3 | `.?AVMdxHWIO@@` | IO vtable | `0xef858` | `0xf7c98` | `0xf7c88` | `0xf7c98` |
| E1 | export `arkGetCurrentMode` | gate | present | present | present | present |
| G1 | gamemdx name table: qword → `"drawFont\0"`, then a fn qword (likewise `drawFontCenter`, `getDrawFontSize`, `drawSprite`, `getSpriteSize`) | draw-log detour targets | `0x2c24d0` → `0x6ac0` | `0x2c96a0` → `0x6b50` | `0x2e1700` → `0x6b10` | `0x2e1710` → `0x6c10` (20261027: `0x6be0`) |

Notes:
- **IO slot semantics** were verified by disassembling the slot getters on 20260224 / 20260721 /
  20260915, which give the identical mapping. On **20250805** the MdxHWIO vtable is ordered
  differently: START is slot 52, and slots 49–51 are plain field getters. Its instance calls
  different slots. INFERENCE: the semantic mapping holds there too. The existing operator
  controller already treats the 20250805 IO field map as unverified.
- **Mode ids are not stable.** 20250805's skip set is {0x16, 0x1a, 0x1d–0x1e}, not {0x17, 0x1b,
  0x1e–0x1f}. Key all per-page behaviour by **node name**.
- The draw path uses an **A6-style pattern with two expected hits**. Take both offsets from the
  match, and add the pattern to `scripts/sig_harness/report.py` if it is ever promoted.
- **Sweep reminder:** A2 reads `match+16` and the instruction after the match, and A4 / A6 read
  bytes inside the match. Run `shape_diff.py` before shipping.

---

## 5. Proposed implementation

### 5.1 Model (pure, harness-mountable `operator_rows_logic.rs`)

Each frame, inside the IO-dispatcher detour and only while mode == 4 and the instance is
validated:
1. `node = *(instance + node_1e8)`. Read `type` and `name` (`property_node_name`). Set
   `page = *testModeState`.
2. If `type == "menu"` (the Instance draws it), read `list/itemCount` and `itemCursor`. For each
   `item<i>`, read `label`, `positionX/Y`, `align`, `selected/action` and `selected/node`.
3. If `type == "check"` and the name is one of `soundOptions`, `gameOptions`,
   `closingTimeOptions`, `coinOptions`, `networkOptions`, `ecomodeOptions`, `clock` or
   `lampCheck`, read the same rows plus `offsetX` and `selected/name`. Only when `page->state ==
   0`.
4. Read `page->state` for the dialogs: 2 (save prompt) and 6 (confirm). The factory page uses
   its own state (§1.1). For those, prefer the draw-log text match on `YES` / `NO`.
5. Cache the result per `(node, label set)`. Re-read only the cursor every frame.

### 5.2 Geometry

- Primary source: the §3.2 draw log, which gives exact rects of the rows actually drawn.
- Join the rects to item indices by `(x, y)`.
- Hit rule:
  1. Among drawn selectable rows whose x-band (label start − 1 % … value end + 1 %) contains the
     touch, pick the row with the **nearest centre y**.
  2. Accept the touch if it lies within `max(h, ½ × gap to the neighbour row)`.
  3. Rows that were not drawn this frame are not targets (hidden coin rows, `<EX SCORE>` when
     off).
- Fallback when the draw log is unavailable:
  - `rect = (positionX, positionY, positionX + labelLen × cw, positionY + ch)`, with `ch ≈ 2 %
    × debug_ui scale`. INFERENCE; measure once live.
  - The coin-page visibility rules: freeplay from `arkGetTestModeSettingsS32("coinOptions/freeplay/current")`.
- Touch → percent: use the same canvas map as the operator cluster (`touch_input::canvas_map`),
  then percent of the space the ark draws in (§1.2: back-buffer vs letterbox; check live).

### 5.3 Actuation

| Situation | Tap on unfocused row i | Tap on focused row |
|---|---|---|
| Instance menu (`mainMenu`, `ioCheck`) | **Δ-step, closed loop:** pulse P1 DOWN or P1 UP along the shorter wrap direction, one pulse per ≥ 2 dispatcher frames. Re-read `itemCursor` after each pulse. Stop at i, or abort when the game skipped past i (i was disabled). Never write `itemCursor` here, except optionally for plain `enter` / `exit` rows whose `selected/node != ecomodeOptions`; those are always enabled | P1 START pulse (ENTER). For EVENT / GAME MODE require a confirm, because it **leaves the test menu and saves** |
| Option page (state 0) | **Direct write** `list/itemCursor = i` via `XCnbrep70000ac`, after checking type 6 yourself. Never call ark's `setPropertyValueS32`, which `INT3`s on a mismatch. Fallback: Δ-step | `action` value: no ENTER. Offer ◀ / ▶ zones on the value column: P2 LEFT / P2 RIGHT pulses, and P2 hold for repeat. `exit` / `save_exit` / `enter`: P1 START. `factset`: P1 START behind a confirm (it resets the page's values immediately; saving is still separate) |
| Clock | direct write only (stepping changes the time on rows 1–3) | rows 1–3: ◀ / ▶ = P1 UP / DOWN (the page's own ±hour / min / sec mapping); others as above |
| YES / NO (page state 2 / 6, factory 0 / 1 / 5 / 6) | tap YES = P1 LEFT (yes = 1); tap NO = P1 RIGHT (no) | the second tap on the highlighted (red) choice = P1 START. Both choices are drawn every frame, so the draw log shows which one is red |
| Display pages (input / IO checks) | — | offer a "TEST + SERVICE = EXIT" action only if `input_manager` can hold the TEST level (`+0x617`) and pulse the SERVICE edge (`+0x609`). INFERENCE: the current operator seam provides edges only |
| Virtual coin, shop name, bookkeeping | keep the arrow cluster (no row taps) | — |

General rules:
- Keep the existing R84 cluster as the universal fallback.
- **Change its LEFT / RIGHT to press P2 LEFT / RIGHT** (or add P2 ◀ / ▶). P1 LEFT / RIGHT
  duplicate UP / DOWN on every list, so the cluster cannot change values today. Check that
  `input_manager`'s P2 override path reaches the ark (the edge-byte table already has P2
  columns).
- All pulses for side 0, except value-change, which is side 1.
- Keep `operator_logic::ENTER_INTERVAL_MS`.

### 5.4 Ownership

- A new `services::ark_debug_draw` would solely own the gamemdx `drawFont` detour (A1 / G1
  derivation, published in `signatures.rs`). It exposes a per-frame snapshot that is swapped on
  the render thread.
- `touch_controls::controllers::operator` would gain a `rows` mode, with the pure part in
  `operator_rows_logic.rs`. It consumes that snapshot plus the tree model.
- No ark code detours are needed. Tree reads and writes go through libavs exports, using the
  ark's own call shapes.

### 5.5 Safety

- Wrap every tree access in a null check on each `property_search` result, and check the type
  before each read.
- Never write `itemCursor` on Instance menus to a row that is not provably enabled (§2.3).
- Fail closed: if any anchor or tree read fails, show only the arrow cluster.
- Score integrity is not affected, but operator settings persist. `virtual_9` saves on exit, and
  SAVE AND EXIT and factory resets also persist. Keep commits (save, factory, game / event mode)
  two-tap, with a visible confirm.

### 5.6 Rejected / optional

- **Writing the dormant touch flags:** instance `+0x208` / `+0x209` / `+0x20c`, page
  `+0x191f4…fc`. The code reads them as "button pressed this frame" and nothing clears them, so
  a one-frame set/clear would be needed around the ark update. It is more fragile than the
  proven IO pulses.
- **Swapping `instance + 0x38` / `+0x40`** (the draw callback pointers; pages use the same
  table, VERIFIED) instead of the gamemdx detour: it would need re-arming on every test-menu
  entry. Viable if a gamemdx detour is unwanted.

---

## 6. Risks

- **The Instance-menu hang** (§2.3) if anything writes the cursor to a disabled row.
- **The stale `G_inst`** across test-menu sessions. Always validate the vftable, `is_readable`
  and mode 4.
- **Threading:** tree access off the ark thread races its writes (labels are rewritten, cursors
  forced).
- **The 20250805 build:** different instance layout, page mode offset, mode ids and IO vtable.
  The IO semantics there are INFERENCE.
- **Row pitch is only 2 % of the height** (≈ 14 px at 720p, ~8 mm on a 32" panel), so taps can
  land between rows. Use nearest-centre hit-testing plus feedback, and consider enlarging the
  hit band to the full column width.
- **SERVICE doubles as value +1** on value rows. Never use it as ENTER.
- **The sound page plays test tones** on every cursor change, including written ones.
- **The coordinate space on 4:3 / SD outputs** (§1.2) is unresolved. It affects every rect.
- **Value hold-repeat** counts ark polls (> 15, then every 3rd). A P2 hold from
  `request_menu_hold` must keep the level up across those polls.

## 7. Check live (diagnostic build first)

1. On entry: log `G_inst`, the vftable match, `node_1e8` name / type, `itemCount` /
   `itemCursor`, and `testModeState` / mode / state per page change.
2. Dump the draw log once per screen: text, x, y, w, h, colour. Confirm:
   - top-left anchoring
   - the colour values
   - that the `(x, y) == positionX/Y` join holds
   - `h` at the default and at `test_menu_scale ≠ 1`
3. A 4:3 output (SD letterbox): which percent space the text uses.
4. P2 LEFT / RIGHT injection reaches the value items (sound volume, coin options).
5. Direct `itemCursor` write on an option page and on the clock: the highlight moves next frame,
   with no side effects (except the sound tone).
6. A Δ-step on the main menu past a disabled EVENT MODE (free play off): the game skips the row
   and the loop aborts cleanly.
7. Thread identity: the IO-dispatcher detour thread vs the `drawFont` detour thread vs the
   render-thread widget code.
8. 20250805, if it is still supported: re-verify the IO slot semantics (§4 note) before enabling.
