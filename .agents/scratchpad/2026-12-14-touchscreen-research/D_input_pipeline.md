# D — End-to-end input pipeline & touch capture / gesture layer

Research area D of the touchscreen-native study (2026-12-14). Read-only research;
addresses are file-relative to `0x180000000` and tagged with their build. `decomp:`
= the dance-dance-decompiled-world repo (`decomp:src/gamemdx/...` and
`decomp:src/arkmdx/...` are 20260915 sources). Modpack paths are repo-relative.

Evidence tags: **VERIFIED** = read in Ghidra (named program) or in modpack source;
**DECOMP** = read from the matched decomp source (20260915), not re-disassembled;
**WEB** = public documentation/source (URL given); **INFERENCE** = reasoning, not
observed.

---

## 0. Summary

1. **The game has no pointer input at all.** gamemdx 20260915/20261124 import 37
   USER32 functions and none of them read a pointer (no `GetCursorPos`,
   `ScreenToClient`, `RegisterTouchWindow`, `GetTouchInputInfo`, `ShowCursor`,
   `GetRawInputData`). The strings are absent too, so nothing is resolved by name
   at run time either. They import 39 libafp ordinals, and ordinals 12 and 13
   (`afp_layer_set_mouse_status` / `afp_layer_set_mouse_wheel`) are not among them.
   The game's own WndProc (`FUN_1802459a0`, 20260915) **swallows** `WM_MOUSEMOVE`
   and `WM_[LR]BUTTON*` (it returns 0), and DirectInput8 creates a system-mouse
   device that is never assigned to a consumer. arkmdxbio2 20260915 imports only
   `GetAsyncKeyState` (its debug-keyboard players) and `ChangeDisplaySettingsExA`
   from USER32. The ark touch getter (`FUN_180009d10`, core-IO vtable +0x260) has
   exactly six indirect call sites, in four functions, all of them operator
   test-mode or calibration code. **VERIFIED**
2. **One input bus.** Each frame, `pads_poll` (`0x180023820`, 20260915) calls the
   ark exports and builds a 29-bit button space per pad in the `PadClock` global
   (`pad_states`, `0x1806f2cf0`). That space has hold, trg, rep and rel words plus
   per-button press/release times. Older actors read the trg and rep words
   directly. The `sequence::` Component screens read the committed hold bits
   through `InputEventDispatcher::onUpdate` (`0x18004d1d0`), which builds
   `sequence::InputEvent { std::set<int> keys; int player_side; int counter;
   bool is_pressed; }`. **The event has no coordinate fields.** This corrects the
   reading in the feasibility doc that +0x20/+0x24/+0x28 might be x/y. **DECOMP**
3. **The key-code space is fully mapped (§1.3).** Menu: 0 Start, 1 Left, 2 Right,
   3 Up, 4 Down. Foot panels: 5–8. Pinpad: 9–20. Duplicates for repeat: 21–25.
   26–27 are synthetic credit/start bits and 28 is the e-amusement button. The
   dispatcher's "500/200 ms" values are **long-press thresholds** (Start = 500 ms,
   every other button = 200 ms). The repeat interval is the `InputLock` delay of
   0.2 s. Event codes add +0x20 for a release, +0x40 when a long press starts and
   +0x80 when a long press is released. A chord is an event whose set holds two
   keys. **DECOMP**
4. **The best injection seam is the one already in use:** the ark digest override
   words, plus the post-dispatcher edge bytes. They reach all three consumer
   layers: gamemdx `pads_poll`, ark-internal scenes and the TEST menu. Two things
   block a second producer such as touch. First, `input_manager` holds a *single*
   `InjectionProvider` slot that SMX owns. Second, the menu override is gated on
   `SMX_INJECTION_ACTIVE`. A generic "synthetic menu hold/pulse" API is needed,
   modelled on `request_pinpad_pulse` (§1.5).
5. **The capture code works but is press/release only.** `smx_hardware/touch.rs`
   has no move tracking, and it stores a contact only when the down event lands
   on an overlay button. On real Windows Win8+, one finger can register **up to
   three contacts**: one from `WM_POINTERDOWN`, which is observed and then
   forwarded, one from the promoted `WM_TOUCH`, which is consumed, and one from
   the promoted `WM_LBUTTONDOWN`. That is harmless for overlay buttons but fatal
   for gestures (§3.4). Coordinate mapping is correct for 16:9 outputs. It is
   **wrong for the 4:3 SD present modes** (crop and letterbox) of
   `custom_resolution` (§3.3).
6. **Platform behaviour:**
   - Win8+ delivers `WM_POINTER*` first. When those reach `DefWindowProc`, they
     are promoted to `WM_TOUCH` (if the window is registered) or `WM_GESTURE`,
     then to mouse messages tagged `0xFF515700`.
   - Press-and-hold-to-right-click and contact visuals can be disabled per window.
   - Under CrossOver on macOS, only mouse messages arrive, single contact (seen
     on the cabinet).
   - spice2x attaches its touch stack only for touch games, so DDR has none. Its
     ImGui overlay does hook the game window's WndProc for mouse input. That is a
     chain-order interaction, not a conflict.
   - On SMX cabinets the touchscreen **is the main 43/55/65″ game display**, an
     IR frame. So "touch the game's UI directly" is physically meaningful there.
     It is not on DDR cabinets, which have no touch hardware.
7. **Safety:**
   - Navigation-only synthesis is indistinguishable from cabinet buttons and
     needs no `score_guard` taint.
   - The layer must not run during GAMEPLAY (canonical 28) and should work from a
     scene *allowlist*. It must never synthesize panel slots 5–8.
   - While the mod menu is open, game-side reads are already zeroed, but the
     touch layer itself must stand down.

---

## 1. Q1 — Game-side input path

### 1.1 Per-frame order (`Application::v5`, 0x3070, 20260915) — DECOMP (`decomp:src/gamemdx/Game/Application.cpp`)

```
[main loop] pump_messages (PeekMessageW → DispatchMessageW → game WndProc / our subclass)   INFERENCE: same thread
FRAME_STEP 0x72a  ++input_frame_stamp; hid_sweep_devices; update_curve_outputs;
                  refresh_input_masks();   // me::hid DI8 keyboard/joystick → input_slots (dev path)
                  refresh_ready();
                  pads_poll();             // ark exports → PadClock (pad_states)   ← THE game read
FRAME_STEP 0x72f  status_texts_step();     // lights_update + arkMDXUpdate (has_step_result)
FRAME_STEP 0x73c  root->sendMessage(0x102); task_update_tree(root)
                  // sequences/actors/Components run here; InputEventDispatcher::onUpdate
                  // reads the COMMITTED hold bits and emits sequence::InputEvents
FRAME_STEP 0x749  11-layer walk → layer->v4()   // overlay_draw's layer-dispatcher detour
                  // → widget_renderer::dispatch_frame → input_manager::poll()  (MODPACK)
FRAME_STEP 0x769  arkMDXDraw …
```

Consequence (INFERENCE): the modpack's `on_frame` callbacks, and therefore any
touch recognizer driven from them, run **after** the game consumed this frame's
input. Anything they publish is seen at the next frame's `pads_poll`, about one
frame of latency. The ark IO dispatcher (`MdxHWIO` vtable +0x28 =
`FUN_1800d0e90` in arkmdxbio2 20260915, VERIFIED via the vtable at `0x1800f7c98`)
is reached only through the vtable. `arkMDXUpdate` (`0x1800d3f40`) does **not**
call it (VERIFIED disasm: it is a one-shot init latch). Which thread calls the
dispatcher, and when, was **not pinned** in this pass (open question §8.1).
Cabinet deploys of SMX injection prove the round trip works.

### 1.2 `pads_poll` → `PadClock` — DECOMP + VERIFIED call shape

`pads_poll` (`0x180023820`, 20260915 — VERIFIED it calls the ark fn-pointer slots
`DAT_1806f2298/2278/2280/2288/2290` (Start/Left/Right/Up/Down), the panel slots
`22a8..22c0`, and 10-key `22e8`). Decomp body: `decomp:src/gamemdx/Game/arrow_renderer_draw.cpp`.

- `pad_states_clear()` zeroes hold/trg/rep/rel of all four 0x498 blocks.
- Per pad 0/1: it builds `bool buttons[29]` from the **first out-arg (LEVEL)**
  of each getter. The second out-arg (the ark's EDGE byte) is ignored by
  gamemdx. gamemdx derives its own edge in `pad_button_update`.
- `pad_button_update(pad, button, down, press_ts, release_ts)` (`0x1800234d0`)
  sets `hold`. On count == 0 it sets `trg`, `rep` and pressTime. Further `rep`
  pulses come at frame counts `first_repeat_delay`, `second_repeat_delay`, then
  every `interval`. The defaults from `set_defaults` (`0x23310`) are 20, 30 and 2
  frames. Up/Down duplicates 24/25 use 10, 11 and 1, a fast scroll. On release it
  sets `rel` and resets the count. **Repeat is frame-count based**, so it runs
  faster at more than 60 fps; the decomp's `RECON_MSABI` note says the same.
- `pad_states_commit()` (`0x1800235d0`) copies the live blocks (0 = P1, 1 = P2 at
  +0 / +0x498) to the committed blocks (2, 3 at +0x930 / +0xDC8). Then
  `settle(1,2)` and `settle(3,4)` run: when Left+Right or Up+Down are both held,
  the **earlier-pressed** button loses trg/rep. It also ORs in synthetic bits:
  26 = `0x4000000` (credit/service change with credits ≤ 0) and 27 =
  `0x8000000` (Start-trg while credits ≤ 0, free play or a cardless label).
  NOTE: `docs/input_system_research.md` calls blocks 0/1 "P1 left/right
  (doubles)". The decomp says live P1/P2 then committed P1/P2. Treat that doc's
  layout as superseded (DECOMP).

### 1.3 Key-code space (PadClock bit index = InputEvent key) — DECOMP

| bit | source | meaning |
|---|---|---|
| 0 | `arkMDXGetStart` | START |
| 1 | `arkMDXGetLeft` | MENU LEFT |
| 2 | `arkMDXGetRight` | MENU RIGHT |
| 3 | `arkMDXGetUp` | MENU UP |
| 4 | `arkMDXGetDown` | MENU DOWN |
| 5 / 6 / 7 / 8 | `arkMDXGetPanelLeft/Down/Up/Right` | foot panels L/D/U/R (with press/release times) |
| 9..18 | `arkMDXGet10Key` keys[0..9] | pinpad digits 0–9 |
| 19 | keys[10] | pinpad "00" |
| 20 | keys[11] | pinpad decimal |
| 21 / 22 / 23 | Right / Left / Start | duplicates (default repeat) |
| 24 / 25 | Up / Down | duplicates with fast repeat (10/11/1 frames) |
| 26 | commit | credit/service changed while credits ≤ 0 |
| 27 | commit | START-trg while credits ≤ 0 / free play / cardless |
| 28 | `arkGetIOEAmusementHold` | e-amusement button (only when `range_value_or_six()==5` and shop open) |

Modpack mapping: `input_manager::inject_slot` 0..4 is **Start, Up, Down, Left,
Right**, which is *not* the gamemdx order. The digest mask bits are Start 0x01,
Left 0x02, Right 0x04, Up 0x08, Down 0x10 (VERIFIED, `src/services/input_manager.rs`
`MENU_DIGEST_MASK`).

### 1.4 `sequence::InputEventDispatcher` → `InputEvent` — DECOMP (`decomp:src/gamemdx/Game/Sequence/sequence__InputEventDispatcher.cpp`, 20260915)

- The ctor (`0x18004cdf0`) builds `states[0/1].f8 = 200`. That is the
  `HoldThresholds` fallback, so every button counts as "long" at 200 ms. It also
  sets `states[p].values[0] = 500` (Start is long at 500 ms) and
  `long_press_enabled[0] = true` (only Start uses long-press semantics). Two
  `selectmusic::InputLock`s with `delay = 0.2`.
- `onUpdate` (vtable impl `0x18004d1d0`): for each *enabled* player
  (`player_enabled[p]`, +0xE8), `update_pad_hold_times` (`0x180021fc0`) reads
  **`pad_states->pads[p].hold` (committed block)**. It accumulates ms per button
  using `timeGetSystemTime`. Then it processes group 1 (keys 0..4) and group 2
  (keys 9..19). Group 2 is skipped while the player's InputLock is locked. In
  priority order:
  - `+0x80` long press released (long-press-enabled keys);
  - **chord**: a single event with two keys, when one key goes down while the
    other is held (`link_cell_pair`, `0x1800222f0`);
  - `+0x40` long press started;
  - `+0` press on the rising edge (keys without long-press semantics);
  - for long-press keys (Start): `+0x20` on release, plus `+0` on release *if
    not latched long*. **Start "press" fires on release, if released before
    500 ms.**
  - auto-repeat: once a key `isLong` (held ≥ 200 ms), `run_then_lock` re-sends
    `+0` whenever the InputLock is free. The lock is 0.2 s, so the repeat
    interval is 200 ms.
  Most events call `lock_input(player)`, which locks that player for 0.2 s.
- The event: `InputEvent { std::set<int> keys @+0; int player_side @+0x20; int
  counter @+0x24; bool is_pressed @+0x28 }`, 0x30 bytes
  (`decomp:src/gamemdx/include/types/sequence/InputEvent.h`). The handoff is
  `GridPanelView::onInput(event)` (dispatcher slot 4 → `input_callback` +0xC8).
  **Correction to `docs/touchscreen_native_feasibility.md` §3.1/§11:** the
  "+0x20/+0x24/+0x28 maybe x/y" fields are player side, counter and pressed
  flag. The event carries **no spatial data**, and the touch-native layer cannot
  ride on it to deliver coordinates.
- Older, non-Component screens read `PlayerPad.trg/rep` directly. For example,
  `sequence::entry::PaymentWindowActor` reads trg bit 0 and rep bits 1..4
  (`decomp:src/gamemdx/include/types/PlayerPad.h`), and `pads_trg_any(bit)` reads
  both pads.

### 1.5 Injection seams compared

| Seam | Covers | Cost / risk | Verdict |
|---|---|---|---|
| **A. Ark digest override word** `DAT_180c47f50[player]` (OR'd into every LEVEL read by the ark digest reader) + post-dispatcher **edge bytes** `+0x60D..` | gamemdx `pads_poll`, ark internal scenes (entry flow, counters), operator TEST menu | Already built and cabinet-proven (`input_manager::io_dispatch_detour`, `write_menu_override`, `overlay_inject_post_dispatch`). AOB in the ark only. The dispatcher detour installs only when the derived vtable layout matches the verified one. | **Use this.** Generalize the producer side (below). |
| B. Detour `pad_button_update` (`0x1800234d0`, gamemdx 20260915) and OR `down` | gamemdx PadClock + dispatcher only (no ark, no TEST menu) | New gamemdx AOB per build. 58 calls/frame. Must keep press times sane. | Fallback only. |
| C. Synthesize `sequence::InputEvent` into the dispatcher | Component screens only | Must rebuild the set and InputLock semantics, and match the dispatcher instance per scene. Bypasses PadClock consumers. | No: nothing gained over A. |
| D. Write `PadClock` words directly | — | `pads_poll` clears and rebuilds the words every frame **before** the modpack runs (§1.1), so writes are lost or one frame stale. | No. |

**What A lacks for a second producer** (VERIFIED, `src/services/input_manager.rs`):
- `set_injection_provider` is a single fn-pointer slot that `smx_hardware`
  registers. A touch layer cannot register alongside it.
- `menu_held_snapshot()` and the post-dispatch edge synthesis run only while
  `SMX_INJECTION_ACTIVE`.
- The lazy detour install fires when `INJECTION_PROVIDER != 0 ||
  AUX_INJECTION_WANTED`, so the `request_pinpad_injection` precedent already
  shows how a non-SMX consumer forces the install.

Proposed generic API, mirroring `request_pinpad_pulse`, held by atomics and OR'd
into `menu_held_snapshot` independently of the SMX gate:
`request_menu_injection()` (declares the consumer),
`request_menu_pulse(player, menu_button, frames)`, and
`set_synthetic_menu_hold(player, mask)` for "hold to repeat" walks.

**Timing constraints** (DECOMP + INFERENCE):
- A press must be visible at ≥ 1 `pads_poll` (set level → seen next frame) and
  released for ≥ 1 frame to reset `count`. Count in **ark-dispatcher frames,
  not ms**, so the override is published for ≥ 2 dispatcher calls. Recommended:
  3 frames held, ≥ 3 frames released before re-pressing the same button.
- **Start must be released < 500 ms**, or Component screens see a long press
  (`+0x40`) instead of a press. PadClock screens fire on press. A 3–6 frame
  pulse satisfies both.
- Walking N steps (strategy B in the feasibility doc): group-1 presses are not
  gated by `InputLock`, but every press re-locks group 2 and repeats for 0.2 s,
  and many screens animate per step. Space discrete steps by about 80–120 ms,
  or use a synthetic **hold** for long walks: the game's own repeat gives one
  step per 200 ms (Component) or a fast frame-count repeat (PadClock dup bits
  24/25).
- `settle()`: never assert Left+Right or Up+Down together. The earlier one is
  dropped.
- The dispatcher only processes `player_enabled[p]` sides. A synthetic press on
  a non-enabled side is silently ignored on Component screens.

---

## 2. Q2 — Pointer/mouse/touch code in gamemdx and ark

### 2.1 gamemdx imports (Ghidra `list_external_locations`) — VERIFIED

- **USER32 (37, identical count on 20260915 and 20261124):** SetWindowLongW,
  GetDesktopWindow, GetWindowRect, GetClientRect, SetWindowPos, ShowWindow,
  SetActiveWindow, SetFocus, UpdateWindow, **SetCursor**, Peek/Translate/
  DispatchMessageW, LoadIconW, RegisterClassExW, AdjustWindowRectEx,
  CreateWindowExW, SetWindowLongPtrW, PostMessageW, GetMessageW,
  TranslateAcceleratorW, UnregisterClassW, Begin/EndPaint, InvalidateRect,
  PostQuitMessage, SetForegroundWindow, DefWindowProcW, GetWindowLongPtrW,
  GetForegroundWindow, (Un)RegisterDeviceNotificationW, CallWindowProcW,
  GetQueueStatus, PostThreadMessageW, MsgWaitForMultipleObjects,
  RegisterWindowMessageW. **No** GetCursorPos, ScreenToClient/ClientToScreen,
  RegisterTouchWindow, GetTouchInputInfo, GetPointer*, ShowCursor,
  RegisterRawInputDevices or GetRawInputData. String search on 20260915 for
  those names: 0 hits, so they are not resolved dynamically.
- **DINPUT8:** `DirectInput8Create`. `hid_registry_open` creates the system
  keyboard **and system mouse** devices (`decomp:src/gamemdx/me/Hid/Impl/Di8/hid.cpp`).
  Only devices of kind 1 (joystick, via `hid_acquire_pad`) and kind 2 (keyboard,
  via `hid_take_keyboard`) are ever assigned. The kind-3 mouse is created and
  never consumed (DECOMP).
- **LIBAFP-WIN64 (39 ordinals):** 3,4,6,9,15,16,17,18,22,30–35,41–43,45,47–53,56,
  71,85,103,104,106,111–116,122. **Ordinals 12 and 13 are absent on both 20260915
  and 20261124.** In libafp they are `afp_layer_set_mouse_status` (`0x18001bfe0`)
  and `afp_layer_set_mouse_wheel` (`0x18001c0b0`), VERIFIED via libafp's exports.
  No `afp_layer` strings appear in gamemdx. arkmdxbio2 20260915's libafp imports
  also lack 12 and 13.
- `SetCursor(0)` in fullscreen setup (`decomp:src/gamemdx/Game/render_system_init.cpp`),
  and the window class `hCursor = 0`, so the cursor is hidden over the client.

### 2.2 The game window and its WndProc — DECOMP + VERIFIED addresses (`decomp:src/gamemdx/me/Fw/me__fw.cpp`)

- `create_window` / `register_window_class`: class proc `window_class_proc`
  (`0x180245dc0`, 20260915). On WM_CREATE it swaps to `window_proc_forward`
  (`0x180245d50`), which calls `window_proc(GameWindow*, …)` (`0x1802459a0`).
  These are the three DefWindowProcW callers (VERIFIED xrefs).
- `window_proc` handles:
  - WM_PAINT; WM_CREATE (SetFocus/SetForegroundWindow, optional IME detach);
    WM_DESTROY; WM_SIZE.
  - **returns 0** (swallows) for WM_GETMINMAXINFO, WM_WINDOWPOSCHANGING,
    WM_NCMOUSEMOVE, WM_KEYUP/SYSKEYUP, WM_COMMAND, **WM_MOUSEMOVE,
    WM_LBUTTONDOWN/UP, WM_RBUTTONDOWN/UP** and WM_ENTER/EXITMENULOOP.
  - WM_CLOSE / SC_CLOSE → `closeRequested`; Alt+Enter / SC_MAXIMIZE →
    `toggleScreen`.
  - WM_CHAR / WM_KEYDOWN into 32-entry rings; WM_DROPFILES.
  - **No WM_TOUCH, WM_POINTER* or WM_GESTURE handling** (they reach
    DefWindowProc).
- `me::hid::impl::Notifier_` **also subclasses** the window (`window_hook_proc`,
  `SetWindowLongPtrW`, `decomp:src/gamemdx/me/Hid/Impl/me__hid__impl__Notifier_.cpp`)
  to see WM_DEVICECHANGE for HID hot-plug. So the chain is already: modpack
  subclass → (spice2x hook?) → Notifier_ hook → `window_proc_forward`.
- Fullscreen placement: the window is sized to the desktop plus its borders and
  offset by −border/2 (`render_system_init.cpp`). This is why `touch.rs` maps
  fullscreen via the monitor rect, not the client rect.

### 2.3 Ark touch subsystem on 20260915 — VERIFIED

- `pSubIOTouch_` string `0x1800fa908`. Its only xref is the getter
  `FUN_180009d10`, which returns `*(this+0x88)` and logs to
  `/dev/raw/exception_record.log` when it is null
  (`decomp:src/arkmdx/units/DefaultArkCoreIO.cpp` around line 790; line 0x3ca in
  the original source).
- The getter is referenced from 6 data slots: vtables `0x1800f7ef8`,
  `0x1800f8378`, `0x1800f9e28`, `0x1800facd8`, `0x18012eb20`, `0x180d4fb10`.
  `0x1800f7ef8 − 0x260 = 0x1800f7c98` is the MdxHWIO vtable (its +0x28 is the IO
  dispatcher `FUN_1800d0e90`).
- **All indirect `CALL [reg+0x260]` sites in the module (6, all `FF 92 60 02 00 00`):**
  - `FUN_180041c60` ×1: test-mode settings apply, inside the `"touchpanelCheck"`
    name branch. It dereferences the returned pointer without a null check, but
    only on that branch.
  - `FUN_180068ab0` ×3: the TOUCHPANEL CHECK page.
  - `FUN_1800ba660` ×1: CalibrationTouch slot 13.
  - `FUN_1800ba8d0` ×1: CalibrationTouch slot 9.
  **No game-flow consumer.** The device slot is not populated on MDX: the
  20260721 masked-store sweep in the feasibility doc §2.1 was not re-run on
  20260915, but the getter's null-log path and the absence of any non-test
  consumer make the point moot.
- gamemdx has no path to core-IO +0x260. It talks to the ark only through the
  `arkMDX*`/`arkGetIO*` export table (`decomp:src/gamemdx/Game/ArkEntryLoader_load_ark_entry_points.cpp`),
  which has no touch export.

---

## 3. Q3 — The capture layer as built (`src/mods/smx_hardware/touch.rs`)

### 3.1 Mechanism — VERIFIED (source)

- **Window discovery** is paced 2 s retries from the per-frame `tick()`.
  `EnumWindows` keeps the biggest visible client area in this PID and requires
  at least 320×240. It excludes the console and blocklists windows that could
  not be subclassed (the conhost lie). It walks `GW_OWNER` up to 4 hops: the
  spice2x `D3DProxyWindow` popup → its owner (fullscreen deploy #2).
- **Subclass**: `SetWindowLongPtrW(GWLP_WNDPROC)`, chained with `CallWindowProcW`,
  body under `catch_unwind`. `RegisterTouchWindow(hwnd, 0)` is best-effort. The
  subclass also owns the SC_CLOSE / WM_CLOSE → transport shutdown → 1.5 s →
  `TerminateProcess` path. Because the close handling lives in the touch module,
  a new touch service must keep owning or forwarding it, or the "X doesn't
  close" hang returns.
- **Delivery paths:**
  - WM_TOUCH: `GetTouchInputInfo` with ≤ 10 points. Coordinates are 1/100
    screen px → `ScreenToClient`. Only `TOUCHEVENTF_DOWN/UP` are used.
    **Consumed.**
  - WM_POINTERDOWN/UP: id from `wParam & 0xFFFF`, screen coordinates from
    lParam. **Observed and forwarded.**
  - WM_LBUTTONDOWN/UP: client coordinates, contact id `u32::MAX`. Forwarded.
- **Contacts**: `Vec<(contact_id, button_index)>`, max 16. **A contact is
  recorded only when its down hit an overlay button.** Release is by contact
  id, never by position (the fix for drag-off sticking).
- **IR debounce**: a release is deferred `DEBOUNCE_MS` (default 150, mod-menu
  row "Touch Debounce", 0–1000). A re-press of the same *button* cancels it,
  and it drains in `tick()`. This debounce works per button, not per contact.
- **Threading**: the WndProc body uses Mutex and atomics. `tick()` runs from
  `input_manager::on_frame` on the game/render thread.

### 3.2 Coordinate model

- **Model space 1280×720 is correct for the game's UI at every 16:9 output.**
  `custom_resolution::logical_screen` feeds the app layer and the four libafp
  render callbacks a constant 1280×720 canvas. The walker scales it to the
  physical viewport (`src/mods/custom_resolution/logical_screen.rs` module doc).
  1080p, 1440p and 4K all render the same canvas, so touch → canvas is a pure
  scale of the client rect (windowed) or the monitor rect (fullscreen-covering
  window). That is what `client_to_model` does. VERIFIED (source)
- Non-uniform stretch, such as a 16:10 monitor in "covers" mode or a resized
  window, is still mapped correctly, because x and y scale independently. D3D9
  Present without a dest rect stretches the same way (INFERENCE).

### 3.3 Gaps

1. **4:3 SD present modes are mis-mapped** (VERIFIED source + INFERENCE on the
   math). For a 4:3 output, `custom_resolution` renders a 1280×720 picture and
   lets the engine's `letterbox_rect_fn` present it:
   - `Sd(Crop)`, mode 1 (the default; the engine requests it at every scene
     transition): a 960-px **centre crop**. `canvas_x = 160 + client_x·960/w`,
     `canvas_y = client_y·720/h`.
   - `Sd(Letterbox)`, mode 0 (also what the TEST menu requests itself): a
     **width-fit letterbox**. `band_h = w·9/16`, `off = (h − band_h)/2`,
     `canvas_x = client_x·1280/w`, `canvas_y = (client_y − off)·1280/w`, and
     points in the bars are rejected.

   `touch.rs` applies `x·1280/w, y·720/h` in both cases. The fix is for
   `custom_resolution::letterbox` to publish the effective mode it passes to the
   original, an atomic written per call; the detour is installed only for SD
   plans. The touch service then reads a `present_transform()` accessor.
2. **No move tracking**: WM_POINTERUPDATE, `TOUCHEVENTF_MOVE` and
   WM_MOUSEMOVE are all ignored. A drag needs all three paths, plus
   `SetCapture` on mouse down / `ReleaseCapture` on up. Without capture, a drag
   that leaves the client loses its up event under the mouse path. Win8+
   pointers are captured implicitly. It also needs WM_CAPTURECHANGED and
   WM_CANCELMODE (mouse) and WM_POINTERCAPTURECHANGED /
   `POINTER_FLAG_CANCELED` (pointer) as **cancel** events. spice2x's
   `SpiceTouchWndProc` shows the mouse capture/cancel pattern
   (https://raw.githubusercontent.com/spice2x/spice2x.github.io/main/src/spice2x/touch/touch.cpp, WEB).
3. **Contact id spaces collide**: pointer ids, touch `dwID`s and the mouse's
   `u32::MAX` share one `u32` namespace. Tag ids by source.
4. **DPI**: if the process is not per-monitor DPI aware on a scaled display,
   mouse and pointer coordinates are virtualized. `TOUCHINPUT` coordinates are
   documented as physical. This is an open question (§8.4). The current code
   mixes `ScreenToClient` with both.

### 3.4 Multi-path duplication on real Windows (INFERENCE from WEB docs + source)

On Win8+, touch arrives as `WM_POINTER*` first. The `WM_POINTERDOWN/UP` docs say
an unhandled message lets DefWindowProc "generate one or more WM_GESTURE …; if a
gesture is not recognized, DefWindowProc may generate mouse input"
(https://learn.microsoft.com/en-us/windows/win32/inputmsg/wm-pointerup).
`WM_TOUCH` and `WM_GESTURE` are mutually exclusive: registering yields WM_TOUCH
(https://learn.microsoft.com/en-us/windows/win32/wintouch/troubleshooting-applications).
Legacy mouse messages from touch carry `GetMessageExtraInfo() & 0xFFFFFF00 ==
0xFF515700` (https://learn.microsoft.com/en-us/windows/win32/tablet/system-events-and-mouse-messages).

`touch.rs` forwards pointer messages and is registered for WM_TOUCH, so one
finger can produce `handle_down(pointer_id)` + `handle_down(touch_id)` +
`handle_down(u32::MAX)` for the **same physical contact**. For overlay buttons
this is idempotent: same button, held bit, release by contact. A gesture
recognizer would see two or three fingers. It is also the exact "selectively
consumes some pointer input … undefined" case the docs warn about. No
real-Windows touch-path log was found in the SMX planning record (only the
CrossOver mouse-only finding), so this is unobserved on hardware: open question
§8.3.

### 3.5 What to change for drag support (summary)

- One **canonical source per run**:
  - Win8+: handle `WM_POINTER*` for `PT_TOUCH`/`PT_PEN` fully and return 0,
    so nothing is promoted. Do **not** call `RegisterTouchWindow`.
  - Win7 build (`build_win7.sh`): `RegisterTouchWindow(TWF_WANTPALM)` and use
    WM_TOUCH including MOVE.
  - Mouse: accept only when the extra info is *not* the MI_WP signature. That is
    the CrossOver path and the desktop dev path.

  Resolve the pointer APIs with `GetProcAddress`. The `windows` crate 0.58 here
  enables `Win32_UI_Input_Touch` but not `Win32_UI_Input_Pointer`, and static
  imports would break Win7 loading.
- Track every contact (down / move / up / cancel), not just ones that hit
  something. Hit-testing moves to the consumers.
- Move the IR debounce from button level to **contact level** (§5.2).

---

## 4. Q4 — Platform behaviour

### 4.1 Real Windows (WEB unless noted)

- **Default delivery (window not registered):** WM_POINTER (Win8+) →
  DefWindowProc → WM_GESTURE (pan/zoom/press-and-tap…) or promoted mouse
  messages with the MI_WP signature. DDR's WndProc swallows the promoted
  `WM_LBUTTON*`, so stock DDR ignores touch completely. That is consistent with
  §2.2.
- `RegisterTouchWindow`: WM_TOUCH instead of WM_GESTURE ("greedy": once a window
  gets a touch, all touches go to it until focus changes; Getting Started with
  Windows Touch Messages, learn.microsoft.com).
- `EnableMouseInPointer(TRUE)` (Win8+, process-wide, one-shot) makes the mouse
  arrive as WM_POINTER too. **Not recommended:** it is process-global, changes
  how spice2x's ImGui overlay receives mouse input (INFERENCE), and CrossOver
  support is doubtful.
- **Press-and-hold = right-click, flicks, and tap visuals:**
  - Answer `WM_TABLET_QUERYSYSTEMGESTURESTATUS` (`0x2CC`) with
    `TABLET_DISABLE_PRESSANDHOLD | TABLET_DISABLE_PENTAPFEEDBACK |
    TABLET_DISABLE_PENBARRELFEEDBACK | TABLET_DISABLE_FLICKS`
    (https://learn.microsoft.com/en-us/windows/win32/tablet/wm-tablet-querysystemgesturestatus-message).
  - Equivalently, set the `MicrosoftTabletPenServiceProperty` window property.
  - Once WM_POINTER handling is in play, use `SetWindowFeedbackSetting(hwnd,
    FEEDBACK_TOUCH_CONTACTVISUALIZATION / _TAP / _DOUBLETAP / _PRESSANDHOLD /
    _RIGHTTAP / FEEDBACK_GESTURE_PRESSANDTAP, 0, sizeof(BOOL), &FALSE)`. The
    tablet-property route is reported ineffective under pointer messages
    (lindexi, cnblogs; SO 27550373).
  - spice2x does the same for its own touch window ("Disable touch feedback
    indicators", changelog 07/17/2024).
- **Edge swipes** (Win10/11 Action Center / Task View from screen edges) cannot
  be disabled per window. An operator must use the `AllowEdgeSwipe=0` policy or
  kiosk/assigned access. This belongs in the README (INFERENCE, standard kiosk
  practice).
- `TWF_WANTPALM` on the Win7 path disables the palm-rejection delay.

### 4.2 Wine / CrossOver (macOS host)

- **Observed on the cabinet:** under CrossOver the touchscreen arrives only as
  MOUSE messages (WM_TOUCH and WM_POINTER never fire) —
  `docs/smx_hardware_research.md` §4. macOS has no system touchscreen model:
  USB digitizers enumerate as absolute pointers and trackpads as relative mice,
  and winemac.drv emits mouse messages only. So the CrossOver path is a
  **single contact, mouse down / move / up** (INFERENCE consistent with the
  observation).
- Recent upstream Wine has started synthesizing WM_POINTER/WM_TOUCH from X11 or
  Wayland touch, but its per-thread touch table only learns a contact when
  WM_POINTERDOWN reaches DefWindowProc (dawn.wine dwproton issue #52, WEB). That
  matters only for Linux/Proton users. A "consume all pointer messages" design
  needs the mouse fallback there too.

### 4.3 spice2x

- spice2x's touch stack (`touch.cpp`, WEB link above) is attached per game via
  `touch_attach_wnd`, `touch_attach_dx_hook` or `touch_create_wnd`. Raw-input
  touch is the default handler, with fallbacks to Win8 pointer, Win7 touch and
  `-touchemuforce` wintouchemu. Its WndProc turns mouse input into touch points
  and **filters MI_WP-signed mouse messages** (`is_mouse_message_from_touchscreen`).
  The same dedupe rule is recommended here.
- For DDR no touch game module exists. INFERENCE: spice2x's game modules call the
  attach functions only for touch titles. Confirm with an `is_touch_available`
  log line in a DDR spice2x `log.txt` (§8.5).
- spice2x's **ImGui overlay** does hook the game window's WndProc for mouse
  input (graphics hook `graphics_add_wnd_proc`). The modpack's subclass installs
  later, so it sits **in front** and sees clicks while the spice overlay is
  open. A touch layer should stand down while the spice overlay is active.
  There is no public query for that, so an "only act on taps inside the canvas
  when no spice overlay window/cursor is up" heuristic or an operator note is
  needed (open question §8.6).
- Raw-input registration for digitizers does not suppress WM_POINTER delivery to
  other windows (`RIDEV_NOLEGACY` applies to mouse and keyboard only).
  INFERENCE: no conflict. spice2x issue #290 notes raw-input touch "being
  translated into mouse movements (… race condition)".
- **Reuse:** none of spice2x's touch code is reachable for DDR (internal, not
  attached). The SpiceAPI `touch` module targets touch games. The modpack keeps
  its own capture.

### 4.4 SpiceManiaX and SMX hardware

- **SpiceManiaX** (external app, superseded by the native `smx-hardware` mod):
  drew a topmost overlay window of buttons on the touchscreen and sent presses
  over SpiceAPI loopback (orientation record in
  `.agents/planning/2026-08-27-native-smx-hardware-support/research/orientation.md`).
  This is the "overlay of emulated buttons" model. It had a stuck-press-on-drag-off
  bug, fixed natively by release-by-contact.
- **SMX cabinets:** the touchscreen **is the main game display**: a 43″
  Compact, 55″ Standard or 65″ Deluxe "low-latency touch screen". 2027 "Plus"
  units use 120 Hz touch displays (https://stepmaniax.com, https://stepmaniax.com/plus,
  https://stepmaniax.com/support, WEB). The modpack's cabinet deploys found it
  to be an **IR frame**: the beam plane sits above the glass, so a press
  flutters down/up/down (`touch.rs` DEBOUNCE doc). SMX's own UI is touch-driven
  from the stage. So on SMX, "touch the game's UI directly" means touching the
  same 1280×720 canvas the player watches, at arm's length.
- A stock DDR cabinet has **no touch hardware**. Its main screen sits high and
  behind the stage. Touch-native DDR is therefore an SMX-conversion and home or
  dev-setup feature: desktop touch monitors, or a mouse under CrossOver.
- **Physical scale of one logical px** (16:9 width ÷ 1280): 43″ ≈ 0.74 mm,
  55″ ≈ 0.95 mm, 65″ ≈ 1.12 mm (INFERENCE, from the diagonals).
- IR frames typically report 2–10 contacts. Lift jitter and phantom
  "ghost" points between two real contacts are common with IR. Treat second
  contacts as unreliable (INFERENCE).

---

## 5. Q5 — Gesture-layer design inputs

### 5.1 Thresholds (logical 1280×720 px; INFERENCE, tuned for a 55″ IR frame)

| Parameter | Value | Rationale |
|---|---|---|
| Tap slop (max travel for tap / long-press) | **20 px** (≈19 mm @55″, 15 mm @43″) | IR frames jitter by several mm. Desktop slop (~8 dp) is far too tight at this scale. |
| Drag start | cross the tap slop (20 px), then emit deltas from the *crossing point* | Avoids a jump at drag start. |
| Axis lock | after drag start, lock to the dominant axis if \|d_major\| > 2·\|d_minor\| (per controller opt-in) | The wheel is horizontal or vertical. Prevents diagonal noise. |
| Fling | on drag release: velocity over the last **80–100 ms** of samples ≥ **800 px/s**. Cap at about 6000 px/s. | Frame-rate independent with QPC timestamps. |
| Long press | **500 ms** stationary within slop | Matches the game's own Start long-press threshold (§1.4). Avoid shorter, because the IR flutter window is 150 ms. |
| Double-tap | **not supported** | Adds latency to every tap. No DDR action needs it. |
| Debounce ("lift grace") | default **150 ms** (existing `touch_debounce_ms`); **0 for the mouse source** | See §5.2. |
| Multi-tap guard | ignore a new down within 60 ms and 40 px of a just-lifted contact if debounce is 0 | A cheap second line against flutter when debounce is off. |

### 5.2 Debounce at contact level (replaces per-button deferral)

- An `up` is **provisional**. If a `down` arrives within `grace_ms` and within
  40 px of the provisional contact's last position, it **re-attaches** to the
  same contact. The flutter becomes a continuous contact, and the move stream
  continues.
- A **tap is emitted when the grace expires** (or at once when grace = 0). Cost:
  about 150 ms added tap latency on IR frames, acceptable for menus. Long press
  and drag are unaffected, because they emit while the contact is down.
- The SMX overlay can keep its button semantics by consuming
  `Contact{down, up(final)}` events.

### 5.3 Contact policy

- **Hover is impossible.** There are no focus-on-hover or preview-on-hover
  affordances. Every "highlight" must be the game's own cursor moving on
  down/tap.
- **Primary contact:** the first down starts a gesture. Additional contacts are
  ignored for navigation, with no pinch. Exception: in versus scenes, allow one
  primary contact **per side half** so both players can use their own panels at
  once.
- **Cancel rules:** cancel all active gestures on a `scene_manager` transition.
  Callbacks fire *before* the next sequence exists, so contacts become
  "orphaned" and are ignored until lifted. Also cancel on mod-menu open, on
  capture loss (pointer or mouse), and on any GAMEPLAY entry. A contact that
  begins in one scene never acts in another.
- **Off-canvas:** points outside the canvas rect (bars, crop margins) or outside
  the client area are rejected as tap or long-press targets. An in-progress drag
  continues, clamped. Pointer capture (Win8+) or `SetCapture` (mouse) keeps the
  up event.
- **"Starts on one screen, ends on another":** in multi-monitor setups Windows
  maps a digitizer to one display. Implicit pointer capture keeps the stream in
  our window. Coordinates outside the client clamp as above. A touch digitizer
  mapped to a non-game monitor never reaches us; that is an operator setup issue
  (§8.7).

### 5.4 Player-side attribution (one touchscreen, two players)

Existing primitive: `stage_records::side_entered(side) -> Option<bool>`
(`PlayerWork+0x4`, `src/services/stage_records.rs`). Callers fold out the
multiplayer bot through `multiplayer_bot::is_bot_side`, as in
`premium_free::human_entered` and `mod_menu::tabs::editable_sides_now`. The
dispatcher ignores sides whose `player_enabled` is false (§1.4). Recommended
policy, in priority order (INFERENCE):

1. **The element declares its side.** P1/P2 panels in versus song select carry
   their side. The per-screen controller knows this best.
2. **Exactly one human side entered** (1P or doubles) → that side, for any touch.
3. **Both entered (versus)** → by **screen half** of the down point
   (x < 640 → P1). DDR lays out P1 left and P2 right.
4. **None entered** (title, entry, attract): by screen half too. A Start tap on
   the right half joins P2, as on the cabinet. `side_entered == None`
   (unavailable) → screen half.

The bot side is never chosen.

---

## 6. Q6 — Safety

- **Score integrity** (`src/services/score_guard.rs`, VERIFIED doc): taint covers
  plays that are faked (autoplay), incomplete (quick-fail), or assisted
  (training, assist tick, rate, injected song). Synthesized **menu** presses
  through the digest override do not alter any song's outcome and are
  indistinguishable from cabinet buttons, so **no taint is needed**. That holds
  only while the layer is navigation-only. The rules:
  - **never** feed `PANEL_*` slots 5–8;
  - **never** emit pinpad keys during GAMEPLAY. Pinpad gestures there are the
    modpack's quick-restart/fail paths, which taint themselves but must stay
    deliberate;
  - **never** act during the GAMEPLAY scene (canonical 28).

  Implement the gate as a **scene allowlist** per controller, not a denylist.
  Unknown scene (`-1`, manager unavailable) means off.
- **The SMX overlay already injects in any scene.** Menu buttons in gameplay are
  harmless stock behaviour. The touch-native layer is a new, separate consumer
  with stricter gating, and the overlay's hit-test should take priority. If a
  down hits an overlay button, the overlay owns that contact and no gesture
  starts.
- **Mod menu interplay** (VERIFIED, `src/services/input_manager.rs` +
  `src/mods/mod_menu/mod.rs`):
  - While the menu is open, `set_input_suppressed(true)` zeroes **game-side**
    reads of the five menu exports and `arkMDXGet10Key` *after* the impl runs,
    so override-injected presses do not reach the game either.
  - The modpack's own poll (`IN_MODPACK_POLL`) still sees them, and the
    exclusive consumer (`mod_menu::input::handle_exclusive_input`) swallows
    them. This is how SMX touch already drives the mod menu.
  - Touch-native injected presses therefore also appear as modpack
    `InputEvent`s and could trip modpack button gestures. The touch router must
    check `mod_menu::is_open()` and stand down, or later route to a mod-menu
    touch controller. Injected events are not tagged as synthetic in
    `InputEvent`. Add a `synthetic` flag if any consumer needs to tell them
    apart.
- **FFI rules** (AGENTS.md): the WndProc and the frame callback are
  `catch_unwind`-wrapped and panic-free. Do not hold locks across
  `run_on_render_thread`. Hot-path work in the frame callback must stay below
  about 1 ms (the recognizer is O(contacts)).

---

## 7. Recommended architecture — `services/touch_input` (+ router)

```
 WndProc subclass (window thread; INFERENCE = game thread)          services/touch_input/capture.rs
   WM_POINTER* (Win8+, consumed for PT_TOUCH/PT_PEN)  ─┐   one canonical source per boot
   WM_TOUCH (Win7 build only, RegisterTouchWindow)     ├─► RawEvent{src, id, kind(Down|Move|Up|Cancel),
   WM_LBUTTON*/WM_MOUSEMOVE (+SetCapture), non-MI_WP  ─┘           screen_px, qpc_ts}
   WM_TABLET_QUERYSYSTEMGESTURESTATUS → disable P&H/flicks; SetWindowFeedbackSetting(off) once
   SC_CLOSE/WM_CLOSE/WM_DESTROY ownership (moved from smx touch.rs, unchanged)
        │  bounded Mutex<VecDeque<RawEvent>> (cap ~256; drop oldest Move, never Up/Cancel)
        ▼
 input_manager::on_frame callback (game/render thread, once per frame)
   coords.rs   screen → client → canvas (1280×720): windowed / fullscreen-covers (existing
               client_to_model) + SD crop/letterbox via custom_resolution::letterbox
               effective-mode accessor; rejects bars          [pure, harness-mountable]
   contacts.rs per-source id tagging, contact-level lift-grace debounce (§5.2), move
               coalescing (latest pos/frame + 120 ms sample ring for velocity)   [pure]
   gesture.rs  recognizer: Down → (Tap | LongPress | DragStart→Drag*→DragEnd(+Fling)) | Cancel,
               thresholds §5.1, axis lock opt-in                               [pure]
        ▼
 services/touch_router (scene-aware)
   gates: scene allowlist (scene_manager::current_scene; never GAMEPLAY), mod_menu::is_open(),
          spice overlay heuristic; cancel-all on scene change / menu open
   priority: smx overlay hit-test first (it owns the contact) → active scene controller
   attribution: element side → single entered human side → screen half (§5.4)
   actuation helpers:
     input_manager::request_menu_pulse(player, btn, frames) / set_synthetic_menu_hold(player, mask)
       (NEW generic producer on the existing digest-override + edge-byte seam; independent of the
        SMX provider/gate; frame-counted in the ark dispatcher detour; Start pulse < 500 ms)
     input_manager::request_pinpad_pulse (existing)
     semantic actuation (VirtualButton etc.) is other areas' scope
```

Reuse, explicitly:
- `touch.rs` window discovery (owner walk, blocklist, console exclusion,
  `FAILED_HWNDS`), the close-ownership block, `client_to_model` /
  `screen_to_model` and the one-shot delivery diagnostics. Move them into
  `touch_input/capture.rs`. `smx_hardware` then becomes a *consumer*: its overlay
  hit-test subscribes to contacts. This follows the one-detour/one-owner rule
  for the window subclass. Two independent subclasses would work but would
  double the close-ownership logic.
- `overlay_model::hit_test` stays the overlay's own hit-test, called by the
  router with priority.
- `input_manager` digest-override and edge-byte machinery and `PINPAD_PULSE_*`.
  Add the generic menu producer beside them.
- `Deadline` pacing (`core::deferred_work`) for the window search;
  `scene_manager::on_scene_change` for cancels; `stage_records::side_entered` +
  `multiplayer_bot::is_bot_side` for attribution.
- Pure files (`coords.rs`, `contacts.rs`, `gesture.rs`) without `crate::`
  imports, plus a `scripts/validate_touch_input.sh` harness with synthetic event
  traces (flutter, drag, fling, cancel, three-path duplicate).

---

## 8. Open questions

1. **Ark IO dispatcher caller and thread** (`FUN_1800d0e90`, arkmdxbio2 20260915):
   which code calls vtable +0x28, on which thread, and when relative to
   `pads_poll`? This determines exact injection latency and whether a
   frame-counted pulse should count dispatcher calls or game frames.
2. **Message-pump thread:** confirm `pump_messages` runs on the same thread as
   `Application::v5`, so the WndProc never races the frame callback. The code
   is lock-safe regardless.
3. **Real-Windows delivery on the SMX cabinet:** which of the
   `SmxTouch: delivery -- …` one-shots fire (pointer, touch, mouse; probably all
   three)? This confirms §3.4 before the single-source rewrite. A diagnostic
   build should also log `GetMessageExtraInfo` on mouse messages.
4. **DPI awareness** of spice2x / gamemdx processes on scaled displays, and the
   resulting coordinate space of WM_POINTER lParam vs `TOUCHINPUT`.
5. **spice2x on DDR:** confirm no touch handler attaches (look for
   `is_touch_available called by` or `Using touch handler` in a DDR `log.txt`).
6. **spice2x overlay detection:** is there a cheap signal (window class, cursor
   visibility, a SpiceAPI query) that the ImGui overlay is open, so the touch
   router can stand down?
7. **Operator setup:** touchscreen mapped to the game monitor (Tablet PC
   Settings), edge-swipe policy off, and Windows "touch feedback" off if
   `SetWindowFeedbackSetting` is unavailable (Win7). These belong in the README
   once built.
8. **20261124 parity:** confirm the dispatcher constants (500/200/0.2 s) and
   `pads_poll` key mapping on 20261124. The RTTI anchors are stable; the
   addresses here are 20260915 only.

---

## 9. Anchors

| Symbol | Module / build | Address / anchor | Evidence |
|---|---|---|---|
| `Application::v5` frame | gamemdx 20260915 | `0x180003070` | DECOMP |
| `pads_poll` | gamemdx 20260915 | `0x180023820` | VERIFIED (calls ark slots) |
| `pad_button_update` | gamemdx 20260915 | `0x1800234d0` | DECOMP |
| `pad_states_commit` | gamemdx 20260915 | `0x1800235d0` | DECOMP |
| `PadClock::PadClock` (+ `HIGH_PRECISION_INPUT`) | gamemdx 20260915 | `0x180023340` | DECOMP |
| `set_defaults` (repeat 20/30/2 frames) | gamemdx 20260915 | `0x180023310` | DECOMP |
| `pad_states` (PadClock*) | gamemdx 20260915 | `0x1806f2cf0` | VERIFIED (read in pads_poll) |
| ark export slots Start/Left/Right/Up/Down | gamemdx 20260915 | `0x1806f2298/2278/2280/2288/2290` | VERIFIED |
| ark panel slots / 10-key slot | gamemdx 20260915 | `0x1806f22a8..22c0` / `0x1806f22e8` | VERIFIED |
| `update_pad_hold_times` | gamemdx 20260915 | `0x180021fc0` | DECOMP |
| `link_cell_pair` (chords) | gamemdx 20260915 | `0x1800222f0` | DECOMP |
| `InputEventDispatcher` ctor | gamemdx 20260915 / 20260721 | `0x18004cdf0` / `0x18004c440` | DECOMP / feasibility doc |
| `InputEventDispatcher::onUpdate` | gamemdx 20260915 / 20260721 | `0x18004d1d0` / `0x18004c810` | DECOMP+VERIFIED exists / feasibility doc |
| `InputEventDispatcher::handleInput` / `set_callback` | gamemdx 20260915 | `0x18004d1a0` / `0x18004d110` | DECOMP |
| `selectmusic::InputLock` ctor / `lock_input` | gamemdx 20260915 | `0x18004cc20` / `0x18004cc60` | DECOMP |
| `send_key_event` | gamemdx 20260915 | `0x18004e640` | DECOMP |
| `status_texts_step` (arkMDXUpdate caller) | gamemdx 20260915 | `0x18000aad0` | DECOMP |
| game `window_proc` / `window_proc_forward` / `window_class_proc` | gamemdx 20260915 | `0x1802459a0` / `0x180245d50` / `0x180245dc0` | VERIFIED (DefWindowProcW xrefs) + DECOMP |
| `hid_registry_open` (DI8 sys kbd + mouse) | gamemdx 20260915 | `0x180251010` | DECOMP |
| RTTI `.?AVInputEventDispatcher@sequence@@` | gamemdx all | name anchor | feasibility doc |
| `arkMDXGetStart` / `arkMDXUpdate` / `arkMDXDraw` | arkmdxbio2 20260915 | `0x1800d3a40` / `0x1800d3f40` / `0x1800d3c10` | VERIFIED |
| `SingletonArkMDXIO::mdxIO` | arkmdxbio2 20260915 | `0x1800d2f20` | VERIFIED |
| MdxHWIO vtable / IO dispatcher (+0x28) | arkmdxbio2 20260915 | `0x1800f7c98` / `0x1800d0e90` | VERIFIED |
| `DefaultArkCoreIO::touch` (vtbl +0x260) | arkmdxbio2 20260915 / 20260721 | `0x180009d10` / `0x180009d20` | VERIFIED / feasibility doc |
| touch consumers | arkmdxbio2 20260915 | `FUN_180041c60`, `FUN_180068ab0`, `FUN_1800ba660`, `FUN_1800ba8d0` | VERIFIED |
| `pSubIOTouch_` string | arkmdxbio2 20260915 | `0x1800fa908` | VERIFIED |
| digest override words / AOB | arkmdxbio2 (all supported) | `E8 ?? ?? ?? ?? 85 B4 BD ?? ?? ?? ?? 48 8B 5C 24 30` (disp32 @+8, module-relative) | `input_manager.rs` (cabinet-proven) |
| `afp_layer_set_mouse_status` / `_wheel` | libafp 2.13.7 | ord 12 `0x18001bfe0` / ord 13 `0x18001c0b0` | VERIFIED (exports); not imported by gamemdx 20260915/20261124 or ark 20260915 |
| capture layer | modpack | `src/mods/smx_hardware/touch.rs` (`wnd_proc`, `client_to_model`, `try_install`) | VERIFIED |
| injection seam | modpack | `src/services/input_manager.rs` (`io_dispatch_detour`, `write_menu_override`, `overlay_inject_post_dispatch`, `request_pinpad_pulse`, `inject_slot`) | VERIFIED |
| logical canvas / SD present | modpack | `src/mods/custom_resolution/{logical_screen,letterbox,plan}.rs` | VERIFIED |
| side attribution | modpack | `stage_records::side_entered`, `multiplayer_bot::is_bot_side` | VERIFIED |
