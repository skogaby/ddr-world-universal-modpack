# Project Learnings

Hard-won, project-specific engineering facts captured from prior sessions.
These are the subtle traps that compile fine and often survive the first
crash-prone code path, then detonate later — read the relevant entry before
working in the same area.

For the universal safety rules (panics across FFI, allocator matching, one
detour per target, render-thread discipline), see `CLAUDE.md`. For deeper
reference on allocators/hooking and RE address conventions, see
`.agents/steering/rust-hooking.md` and `.agents/steering/reverse-engineering.md`.

---

## LayeredFS textures

### Name-referenced MovieClip textures need donor-clone injection, not auto-inject

**Context:** Migrating a mod off the old `asset_loader::register_arc` path to
LayeredFS so custom textures load from `data_mods/` instead of a packed ARC. The
textures are filter labels (`sefi_version_{key}`) that the game's `filter_item`
BM2D MovieClip applies *by name*.

There are two distinct net-new-texture paths in LayeredFS, and they are NOT
interchangeable:

1. **Auto-inject** (`ifs_textures::inject_new_textures`, triggered by dropping a
   bare PNG into an IFS mod folder whose name isn't in the stock texturelist):
   builds each PNG as its own 1:1 atlas with full-coverage UV (0,0)–(1,1). Correct
   for a sprite you draw yourself via an image widget, where you control the UVs.
2. **Donor-clone** (`atlas_cloner::generate_cloned_atlases` + a
   `texturelist.merged.xml`): composites the PNG at a *donor texture's* pixel
   rect inside a cloned atlas, preserving the donor's UV slot.

If the game (a MovieClip/AFP template) looks the texture up by name and expects it
at a specific atlas position, you MUST use the donor-clone path. The auto-inject
path will "succeed" — the log even says `injected N new textures` — but the label
renders wrong/invisible because its UVs are full-coverage instead of the slot the
template expects. This cost a wasted cabinet deploy: the fix is to mirror what
`custom_options` and `folder_expansion` already do for the same IFS (clone a
plausible donor slot, e.g. `sefi_version_world` for version labels).

### Multiple mods injecting into one IFS must use unique atlas prefixes

**Context:** `custom_options`, `folder_expansion`, and `series_expansion` all
inject cloned atlases into `select_music_option_v3.ifs`.

`merge_xmls` combines *all* mods' `texturelist.merged.xml` files for an IFS (it
iterates `find_all_modfile`), and each mod's `<image>` entries are keyed by
distinct texture names, so the texturelist side coexists fine. The collision risk
is the atlas *blob*: `atlas_cloner` writes the cache file at
`{cache_root}/{ifs_mod_path}/md5(custom_atlas_prefix + "_NNN")`, and `cache_root`
+ `ifs_mod_path` are identical across mods targeting the same IFS. The
`custom_atlas_prefix` is therefore the entire collision key — reusing another
mod's prefix overwrites its atlas blob (last `enable()` wins) and makes its
textures vanish. Keep prefixes unique per mod: `copt_mods` (custom_options),
`cfolder_*` (folder_expansion), `cser_version` (series_expansion).

### LayeredFS is reactive — it only acts on files the game itself opens

A texture name becomes BM2D-resolvable via LayeredFS only by injecting into an IFS
the game opens on its own; LayeredFS never originates an open. There is no runtime
IFS/kbin *writer* in this codebase (only a decoder/reader), so a truly
free-floating "phantom" container can't be synthesized — net-new textures must
ride a host IFS the game loads, or be drawn by an image widget whose UVs you set
yourself. This is why the old `register_arc` (active `arc_load` of a real on-disk
container) was the only way to register textures with no host IFS, and why
removing it means demo-only textures with no host get dropped rather than ported.

### Some IFSes serve textures per IMAGE — a cloned-atlas blob alone renders blank

**Context:** series_expansion's enhanced layout (2026-09-27) declares per-width
VERSION labels whose source PNGs live outside the IFS mod folder.

`select_music_option_v3.ifs` (and its lang siblings) store one `tex/md5(<image
name>)` file per `<image>`, not one per atlas: the package loader opens a file per
image and builds the atlas itself, so the atlas blob `atlas_cloner` writes is never
opened. A declared name is served from `_cache/<ifs>/md5(name)` or from a PNG at
`<mod>/<ifs>/tex/<name>.png`; the legacy series labels only worked because their
PNGs sat at that path. For sources kept elsewhere (to avoid loose-PNG
auto-injection of unused variants), write the per-image blob yourself
(`ifs_textures::prebuild_texture`) and declare the name through the merged
texturelist. The server rejects a PNG larger than the declared size (blank) and
pads a smaller one — normalise first.

---

## Rendering

### CommandList state leaks into downstream renderers

**Context:** Hooking a per-frame render function that emits CommandList commands
(SetShader, SetTexture, SetAlphaBlendMode) and running additional draw work
after the original returns.

The CommandList is a sequential command buffer shared across all renderers in
the scene. Whatever state the original function left bound (shader, texture
slots, blend mode) persists into the next renderer's commands unless that
renderer explicitly rebinds. When appending draw work after the original, save
the bindings vanilla would have left (shader + texture slot 0 + blend mode),
make your state changes, draw, then restore those bindings before returning.
Otherwise downstream renderers (spot renderer, judge effects, etc.) inherit your
state and render with the wrong shader/texture. Restoring only blend mode is
insufficient — shader and texture bindings leak too. (See `mine_render.rs` for
the canonical restore-at-pass-end pattern.)

### BM2D child lookup: layer id (type-1) vs MC id (type-4) are different namespaces

**Context:** Driving an AFP MovieClip sub-child by name from a render override —
e.g. resolving `choice_usr/scroll_usr` under an option row's sub-MC to animate
the value-position marker.

libafp exposes two child-resolvers that look interchangeable but accept
**different id namespaces**: `afp_layer_mc_refer` (`bm2d_api::layer_find_child`)
takes a **type-1 layer id**, while `afp_mc_refer` (`bm2d_api::find_child`) takes a
**type-4 MC id**. The `mc_id` read from a sub-MC at `*(sub_mc+0x08)` is a type-1
layer id, so it must be resolved with `layer_find_child`. Calling `find_child`
with it returns **-1 (not found)** and the dependent op silently no-ops — no
crash, no log, just a missing visual. The first marker implementation used
`find_child` and produced exactly that "nothing renders, no error" symptom;
swapping to `layer_find_child` (which the working `option_usr`/`choice_usr`
texture binds in the same function already used) fixed it. Diagnosed live by
breakpointing both `afp_mc_refer` and `afp_layer_mc_refer` and decoding the
looked-up name from the captured register holding the SSO string fragment —
`afp_mc_refer` for our path returned RAX=-1, the layer variant resolved. Rule of
thumb: when an existing binding in the same code path uses one resolver, match
it; don't assume the two `*_refer` calls are equivalent. The native code is the
tiebreaker — it resolved these marker sub-clips via the layer-id form.

Related: pinning an AFP sub-clip's position every frame (the native per-frame
`afp_mc_op(mc, 0x0f04, …)` write) is also what *stops* it free-running its intro
timeline animation. A mod render override that skips that write lets the clip
play its sweep on every (re)instantiation; reinstating the per-frame position
write fixes the marker AND the unwanted animation in one change. (See
`docs/option_row_marker_render.md` and `custom_options/rows.rs::drive_value_marker`.)

---

## Hooking & engine reuse

### Reusing a judgment path for a synthesized note type

**Context:** Reusing the engine's judgment path for a new note type that
synthesizes per-panel notes (e.g. mines), where the engine's original note type
spans multiple panels at once (e.g. shock arrows).

Downstream listeners of the judgment's dispatched message may gate visual/audio
effects on fields of the note record that implicitly assume the original note
type's panel pattern. The engine's shock-effect listener is the canonical
example: its lane-flash animation fires only if `note->state[first_panel_of_side]`
equals `TRG`, because a real shock arrow sets all four per-side panels to `TRG` —
but a single-panel mine only sets one panel, so the lane flash only fires when
the mine happens to sit on the leftmost panel.

**Fix pattern:** at the dispatch call site, point the message's note pointer at a
stack-allocated *synthetic* note whose fields satisfy the listener's implicit
preconditions (here: all four per-side `state` slots set to `TRG`), copying
through only the fields other listeners actually read (here: `beat_count` for
talent measurement). The real note is preserved intact for
rendering/judgment/cache. Safe because the engine's message dispatch is
synchronous — the synthetic lives the entire dispatch window. When adopting this
pattern, audit every listener of the message to confirm which fields are read
from the note pointer, so the synthetic mirrors exactly what's needed and no more.

### Don't call native game functions from the DLL init thread

**Context:** Calling a native C++ constructor (or any function that transitively
touches game globals) from the hook DLL's init thread to "dry-run" a production
code path for validation.

Don't. The DLL's init thread runs very early in the game's boot — well before the
game has finished populating the runtime state a typical C++ member function
expects (reactive-stream registries, app-heap handle VALUE not just address,
resource-manager singletons, per-subsystem Lazy globals, etc.). Even if the
function's address is resolved correctly and the allocator is matched, the
parent-class ctors invoked inside it will dereference uninitialized globals and
crash with EXCEPTION_ACCESS_VIOLATION inside gamemdx. This happened with
`FUN_180173810` (ArrowColor ctor) at DLL-init time even though the signature
resolved, the donor vtable derived, `game_malloc` was wired, and every Rust-side
invariant held.

For init-time validation of a code path that will later run from a production
game-thread hook, do a READ-ONLY preview — read the relevant `.rdata` (vtables,
string literals) and log what the synthesized state WOULD be, but do not call any
game function that performs meaningful work. Save live execution for a context
where the game itself is about to do the same thing (e.g. inside a builder-hook
detour). Rule of thumb: anything deeper than pure memory reads needs a warm game
to run safely.

**Corollary — even a trivial setter crashes if its backing global isn't built
yet; gate live writes on a hook-fired "ready" latch.** The `timing-offsets` mod
crashed (EXCEPTION_ACCESS_VIOLATION) calling the game's config-map int setter
from its `enable()` (DLL-init thread) to push configured values. The setter
address resolved fine, but the config-map global (`DAT_1806ebcf0`) is created by
the game's *own* sound/input init, which runs AFTER the DLL init thread — so the
setter walked a null map. (Tell-tale: the mod's own hook-substitution log lines
were timestamped ~1s LATER than the init crash.) It's not just ctors — ANY game
function transitively touching a not-yet-initialized global is unsafe at init
time. Clean fix: the mod hooks the setter anyway (for substitution), so the first
time that hook FIRES is proof the map now exists; latch an atomic `MAP_READY` in
the hook and gate every live setter call on it. At boot the init-time push
no-ops and the game's own first publish (flowing through the hook) does the
seeding; runtime pushes (menu changes, re-enable) proceed normally. General
pattern: when you must call a game fn that depends on a lazily-created global,
drive it from (or gate it on) the same hook that proves the global is live —
never from raw init.

---

## Donor-vtable synthesis (custom MSVC C++ objects)

### The RTTI Complete Object Locator lives at vtable[-1]

**Context:** Synthesizing a custom MSVC C++ vtable by copying function-pointer
slots from a donor class's vtable (the "donor-vtable reuse" trick used for
injecting mod-authored OptionElement rows) so the game's scene graph can walk a
mod-owned object polymorphically.

MSVC C++ vtables carry a pointer to the class's `RTTI_Complete_Object_Locator` at
the slot IMMEDIATELY BEFORE slot 0 (i.e. at `vtable[-1]`). `__RTDynamicCast` —
used by game code whenever it checks whether an object implements a secondary
interface — reads through that negative offset; omitting it makes the cast walk
uninitialized memory and raise a C++ exception (magic `0xE06D7363` = `'msc'`). A
mod vtable assembled via `VirtualAlloc`-backed storage must include the donor's
`[-1]` slot: allocate `N+1` qwords (N = virtual slots needed), put the donor's
`*(donor_vtable - 1)` COL pointer at the head, and return a pointer offset by one
slot so callers' `vtable[i]` indexing maps to the compiler's slot numbering.
Symptom when forgotten: allocation succeeds, donor ctor runs, vtable swap lands —
then a crash where the game does perfectly reasonable polymorphic dispatch, logged
as `agcs: Access violation - no RTTI data!` followed by a caught `0xE06D7363`.
Easy to miss because Ghidra shows vtables starting at slot 0 and the COL pointer
at `[-1]` separately.

### `OptionElement` row+0x110 (value-model self-ptr) gates multiple native features

**Context:** Injected custom-option rows (donor-vtable clones) that skip the
native builder's reactive wiring. The builder populates `row+0x110` with a
self-pointer to an embedded `+0xF8` value-model/lambda subobject; our rows leave
it null (the ctor zeroes it, the builder fills it, we skip the builder).

`row+0x110 == 0` is a recurring discriminator the native code uses to decide "is
this row fully wired": at least two distinct option-screen features short-circuit
on it. (1) The slot-7 **value-position marker** render (`option_row_marker_render.md`)
aborts past `+0x110` — we replicate the marker block, which sits before the check.
(2) The **preview-image-box** name getter (`IOptionElement` slot 0,
`option_preview_image_box.md`) does `if (row+0x110==0) return ""` — so our rows
render a blank preview until we override the slot to write the name directly.
Pattern: when a native option feature "does nothing" on a mod row with no error,
suspect a `row+0x110`-gated path, and prefer replicating the post-gate behavior
(write outputs directly from the registry) over reconstructing the `+0xF8`
value-model closure (the per-instance-state trap below). Don't try to populate
`+0x110` itself — it points at a `BM2D::CLayer*`-capturing lambda the builder
constructs against live AFP state.

### Inherited donor slots can depend on unwired per-instance state

**Context:** Donor-vtable reuse where some donor virtual slots install
per-instance reactive state via kind-specific lambdas captured from a C++
anonymous namespace (e.g. an `onCreate` that wires `<lambda128>..<lambda133>`
keyed to an `OptionItem<KIND>` template specialization the mod's row deliberately
doesn't participate in).

Copying such slots verbatim compiles and runs through the first crash-prone path
(registration, RTTI walks), then detonates later when the render pipeline or
reactive streams fire against the unwired per-instance state. Symptoms:
empty-name AFP lookups (`afp_mc_load_bitmap no .`), null derefs inside
clip-animation code, or a caught access violation after a clean-looking
`builder done` log line. Rule of thumb: inspect every inherited slot for
dependencies on fields the donor ctor alone couldn't populate. If a slot reads
`this+<offset>` at a field the per-KIND subscriber wiring was supposed to fill
(e.g. `this+0x118` for the cached AFP sub-clip pointer), override that slot too —
with a catch-all no-op `unsafe extern "C" fn(_this, _a, _b) {}` if the mod row
genuinely doesn't need that method. "Invisible but pressable" is an acceptable
intermediate state; "crashes on first render tick" is not. Safe to inherit as-is:
destructor, initIndex (reads from shared OptionTab value-list), onReset, generic
onTick. Unsafe without an override: `onCreate` (reactive wiring), `render`
(animates per-clip state), and anything else that inspects kind-specific
lambda-populated fields.

---

## Reverse engineering

### Diagnostic build before rewriting on a "broken" test

**Context:** Debugging an apparent runtime read-through failure (code returns a
stale/default value even though the underlying field was updated elsewhere), and
the first in-game test round suggests the implementation is broken.

Before ripping the implementation apart, add one-shot WARN paths to every
fallback branch AND one INFO log dumping the full pointer chain + raw field
value. Ship that diagnostic build and have the user repeat the exact test. Two
outcomes: (a) the logs show the chain genuinely failing somewhere — you now know
exactly which link to investigate, not the whole chain; (b) the logs show the
chain resolving correctly, in which case the earlier "broken" test was likely a
state/timing artifact (player not yet committed to the chart, cache primed before
the relevant option was set, menu change not yet propagated) and the
implementation was correct all along. The second outcome is real here: the
arrow-shape follow-up redeployed with detailed walk logging produced a correct
`raw_shape=6` on the very first chart. Cost of the diagnostic build is ~5 minutes;
cost of blindly rewriting on a bad theory is hours.

### Trace the register back before trusting a "field at offset" claim

**Context:** Resolving a "struct field X lives at offset Y on object Z" claim
derived from decompilation of a function that writes the field (e.g.
"max_tab_count lives at OptionForm+0x08, written via MOV [RDX+8], 5").

Always trace the register feeding the write site BACK through the disassembly to
the function that produced it. In the row-builder case, RDX at the write site was
NOT `param_1` (OptionForm); it had just been reloaded from a stack slot populated
by an ordinary `shared_ptr` copy constructor pulling from `OptionElement +
0x1F8/0x200`. The field actually lives on a separate `TabMetadata` sub-object
reached via the shared_ptr, not on OptionForm. Mis-identifying the owner struct
means every downstream search for additional readers targets the wrong struct.
Mechanically: when the decompiler shows `field = 5` on a pointer you inferred to
be `this`, re-read the assembly for the most recent
`MOV <reg>, qword ptr [<something>]` preceding the write — that's what the pointer
actually is.

### Work out the MI-base `this` before publishing offset claims

**Context:** Reading decompiler output where the function takes `this = row +
some_offset` (an inner multiple-inheritance base `this`, as for virtual methods
dispatched through the secondary/third/fourth MI vtable of a multiply-inherited
class). The decompiler displays all field accesses as offsets from the inner
`this`, mixing small positive and negative offsets freely.

Before publishing any "field at `row + 0xNNN`" claim, explicitly work out which
MI-base `this` is in play. Take a known field (strongest anchor: the row's
position doubles at `row + 0x88/0x90`, or the primary vtable at `row + 0x00`) and
compute what the decompile calls it; the delta is the MI-base offset. Re-express
every other access as `row + (inner_offset + mi_base_offset)`. For
`OptionElement<T>` methods dispatched through the fourth MI vtable at `+0xC8`:
`this - 0x40` is `row + 0x88`, `this - 0x68` is `row + 0x60`, `this + 0x50` is
`row + 0x118`. Mis-attributing by one MI-base slot (0xC0 vs 0xC8, or 0x28 vs
0xC8) silently shifts every field claim by 0x08..0xA0 bytes and corrupts the
downstream design. Also: when a slot "disappears" from a vtable whose layout
you've inferred, check whether that vtable simply ends earlier and what looks
like "slot 8" is actually slot 0 of the next MI vtable.

### Re-verify every load-bearing claim in an RE handoff

**Context:** Receiving a handoff from a prior RE session that summarizes findings
("the visibility handler is at third MI slot 8", "textlayer_bind creates the
BmpString") and proposes a design premised on them.

Re-verify every structural claim against Ghidra disassembly (static) AND live
memory if available (Cheat Engine) before building on it. Bullet-point claims like
"at slot N" and "creates the BmpString if X succeeds" are structurally
load-bearing — if wrong, the proposed design is wrong too. Cost of checking each
claim is 2–3 Ghidra calls; cost of not checking is a research doc that perpetuates
the error. In the scalar-row investigation, a handoff had three wrong claims (a
vtable-slot mis-id, a function-role mis-attribution for BmpString creation, and
offset errors for row fields) — each caught by one disassembly read, and none of
the design based on them would have worked. Treat "what the agent observed in
memory" (offset X had value Y) as evidence, but "what the agent inferred about a
function's role" as a hypothesis needing re-proof.

### A panic in any `extern "C"` hook body aborts the whole process — non-deterministically

**Context:** Non-deterministic boot crash: the window vanishes, nothing in
`./log.txt`, and a stack trace captured on video ends with "thread caused
non-unwinding panic. aborting." on an AVS worker thread
(`dll_entry_init → arkMDXGetServerMessage → ess_eamuse_config_opt_update →
ess_soft_info_get → [libavs config/property funcs] → [our code] → abort`).

That exact message is what Rust emits when a panic tries to unwind **out of an
`extern "C"` function** — unwinding across the FFI boundary is UB, so the runtime
force-aborts. So the crash IS a Rust panic inside one of our hook callbacks; the
non-determinism is just *which* file/timing triggers it. Two things made it
invisible + hard to pin: (1) the default panic handler writes to stderr, which
spice2x doesn't capture — nothing reaches `./log.txt`; (2) the offending hook
(`avs_layeredfs::file_hooks`, the five `avs_fs_*` callbacks + `GetLongPathNameA`)
had no `catch_unwind` and contained `.unwrap()` sites (`CString::new(...).unwrap()`,
`STATE.lock().unwrap()`) — a latent CLAUDE.md-rule-1 violation. The AVS fs hooks
fire on arbitrary threads *including the boot config worker*, so any panic there
(bad path bytes, poisoned lock, interior-NUL CString) aborts at boot.

**Two-part fix, both reusable:**
1. **Install a global panic hook** (`logger::install_panic_hook`, called first in
   `init()`) that routes panic message + `file:line:col` + thread through
   `OutputDebugStringA` at ERROR level. It fires *before* any `catch_unwind`
   swallows the payload, so even a recovered panic is now visible in the log.
   This is why the crash never appeared in `log.txt` — fixed permanently.
2. **Wrap every `extern "C"`/`extern "system"` hook body in `catch_unwind`** and,
   on panic, fall through to the original unmodified call (serve the file vanilla,
   skip only our logic for that one call). `retour::GenericDetour` isn't
   `UnwindSafe`, so wrap the closure in `AssertUnwindSafe` (the `scene_manager`
   idiom) — sound here because the recovery path re-invokes the original and
   doesn't depend on any half-mutated state.

**General rule:** audit for hook callbacks lacking `catch_unwind` proactively —
`grep 'extern "C" fn'` vs the `catch_unwind` site list. A hook on a hot/early
path with an `.unwrap()` is a latent non-deterministic abort, not a "can't
happen." Adding init work that shifts boot thread-timing can change how often a
pre-existing race-y panic fires without being its cause (nothing of the new work
was on the crash stack).

**RESOLUTION FOLLOW-UP (2026-07-04):** the two-part fix above was necessary but
NOT sufficient — the crash persisted because the surviving `.unwrap()` was in the
`get_hook!` macro, evaluated BEFORE the `catch_unwind` wrapper in each callback.
The actual trigger was the detour-install race described in the next entry. Also:
the panic hook DID capture the payload on the next crash — the `PANIC at
file_hooks.rs:379` line was in log.txt all along, buried in `ea3-pos:` spam, and
a session concluded "no PANIC line" without grepping. **When checking a boot log
for the panic hook's output, `grep PANIC log.txt` — never eyeball it.**

### Store the detour handle BEFORE enabling it (install race = boot abort)

**Context:** every `retour::GenericDetour` install site. The callback can't
capture, so it reads its own handle back out of a `static mut`/`OnceLock` slot
to call the original through the trampoline.

The instant `hook.enable()` patches the target's prologue, ANY thread may enter
the callback — not just after the installer returns. The pervasive pattern
`enable() → log_info!() → SLOT = Some(hook)` leaves a window (widened by the
`log_info!`'s OutputDebugStringA round-trip) where the callback runs with the
slot still `None`. For a target that foreign threads hit during boot
(`GetLongPathNameA`, called by the AVS config worker inside libavs's file-open,
`FUN_1800082c0`), an `.unwrap()` on that slot is a non-deterministic
process-abort: panic → can't-unwind context → abort. This was the 2026-07 boot
crash; it consistently "stopped" the log at `custom_options: init` only because
the init thread ran ~20ms past the AVS worker's abort before teardown — a
timing red herring pointing at the wrong subsystem.

**Rule:** store the handle into its slot FIRST, then enable; on enable-failure,
clear the slot and report. Use `core/hooks.rs::install_enabled()` (added
2026-07-04, all sites converted) instead of hand-rolling
`GenericDetour::new/enable`. For `OnceLock` slots: `.set(detour)` first, then
`.get().map(|d| d.enable())`. And regardless, the callback must handle a `None`
slot by bailing gracefully (serve the original/a benign default), never
`.unwrap()` — belt and suspenders for the disable/teardown direction, which
`take()`s the slot while a callback may be mid-flight.

## BmpfontSimpleString has TWO alignment fields (2026-08-13)

The `kt::BmpfontSimpleString` line desc carries two alignment dwords, and
the widget API originally wrote the wrong one:

- **`desc+0xA8` = HORIZONTAL per-line alignment** — the render function
  offsets each line by its own PRE-MEASURED width (exact glyph metrics
  from the layout pass): 0 = left, 1 = center (`x += width × −0.5`,
  `DAT_18035a700`), 2 = right (`x −= width`). This is the reliable way to
  center a label about `set_position`'s x — text can change freely, no
  caller-side width math.
- **`desc+0xAC` = VERTICAL block alignment** (a separate mode switch in
  the same render fn; value 3 is a scrolling/marquee-like mode touching
  `state+0x98/+0xA0/+0xA4`).

Writing Center to +0xAC looks like "alignment does nothing" — the string
stays left-anchored (cabinet-observed on the training toast, then pinned
by decompiling the render fn at `render_function`'s match, FUN_18020cca0
on 20260721). `TextWidget::set_alignment` now writes +0xA8. The
14.8 px/char width-estimate trick (autoplay watermark) remains useful only
where an actual pixel WIDTH is needed (e.g. bounce extents) — never for
centering.

## GamePlayActor +0x178 is garbage until the anchor lands (2026-08-14)

The per-frame RAW music count at `GamePlayActor+0x178` derives from the
clock anchor at `+0x160` (`music_count = vt+0x248() + frameTick −
SOUND_OFFSET − anchor`). Before the run's first `0x1044` broadcast (DPS
state 6) the anchor is 0, so `+0x178` reads as the raw frame tick —
MINUTES-since-boot scale, comfortably inside
`current_raw_music_count()`'s 1-hour sanity range, so the accessor does
NOT filter it (cabinet-observed: `count 304644 ms` at 0.85 s into a
song, which disarmed the Step-4 training loop at entry).

Rules for anything comparing the music count against chart positions:

- Gate on `song_reset::first_anchored_frame()` before the FIRST
  meaningful read (DPS step 7 + actors step 4 + anchor ≠ 0 — the
  silent-start adjust's own gate).
- Even on the first anchored frame, `+0x178` is a per-frame CACHED
  value and can lag the anchor by one frame. Add a credibility check
  where a stale read is load-bearing: a live pre-cascade run can never
  read at/past the CMA `+0x98` song-over threshold, so
  `count < chart_end_raw` is a cheap "the cache caught up" predicate.
- The actor tree (and thus bound/threshold resolution) exists SECONDS
  before the anchor — "resolution completed" is not "clock valid".

## Scene-change callbacks used to fire UNDER the scene-manager mutex (2026-08-14)

`scene_manager::scene_hook` dispatched the `on_scene_change` callbacks
while HOLDING the `SCENE_MANAGER` mutex (the code's own "fire callbacks
outside the lock" comment was a lie). Any callback that re-entered the
scene manager — `current_scene()`, `add_redirect_once`, registering
another callback — re-locked the same non-reentrant `std::sync::Mutex`
from the same thread and DEADLOCKED THE FRAME THREAD: rendering freezes
on the last presented frame, input and the test menu die, only
background threads (spice api/keepalive) stay alive. Cabinet-hit by
training's threshold-restore condition evaluating `current_scene()`
inside the gameplay-exit callback (log_freeze 2026-08-14; the `&&`
short-circuit had hidden it until the first run with written
thresholds).

Fixed at the source: callbacks are now stored as `Arc` internally, the
hook snapshots the list under the lock and fires OUTSIDE it (same
pattern as `song_reset::SUBSCRIBERS`). Corollaries:

- A callback removed concurrently may still fire one final time —
  callbacks must tolerate firing after removal (gate on the mod's own
  ACTIVE latch, which every mod already does).
- Even so, treat scene callbacks like hook callbacks: prefer the
  `prev`/`next` ARGUMENTS over `current_scene()`, and keep them free of
  locks shared with other engine-facing paths ("no locks across engine
  calls" applies — the callback runs synchronously inside the game's
  scene transition).
- Debug signature of this class: the scene-change log line prints, SOME
  mods' exit lines print (registration order), then total frame-thread
  silence while spice api/keepalive lines continue.

## Diff-driven display actors: restore VALUES, leave display latches STALE (2026-08-16)

The gauge HUD (percent family `FUN_180073f90` AND LifeGauge
`FUN_1800709a0`) is diff-driven: the update body EARLY-OUTS while
`displayed_latch == live_value`, and everything interesting — the
gauge_usr color re-label AND the 0x1037/0x1038 danger on/off subtree
broadcasts — lives BEHIND that gate, keyed on the OLD display-state
latch vs a fresh classify. The in-place reset originally "helpfully"
snapped the displayed latch to the restored value and zeroed the state
latch, which (a) held the early-out closed forever (gauge COLOR frozen
until the first judge moved the value) and (b) destroyed the "was in
danger" evidence, so the engine never emitted the danger-off and the
lane kept flashing red.

The rule: when resetting state that a diff-driven display actor
watches, write ONLY the authoritative value fields and leave every
display latch (displayed value, animation velocity, last-state enum,
display-mode) untouched-stale. The next update tick then takes the
full path and the ENGINE performs the re-label and the on/off
transition broadcasts itself — with the correct old state. Emulating
the display side by hand means re-implementing (and racing) the
engine's own transition protocol.

Corollary for RE: a ctor seeding two adjacent fields from one param
does not make them the same thing — LifeGauge `+0x94` looked like
"starting lives" (ctor writes lives to both +0x90 and +0x94) but is
actually the update's last-displayed latch (update ends
`+0x94 = +0x90`). Check the UPDATE function's writes before naming a
field from the ctor alone.

## The ScreenRenderer layer-slot table is NOT walkable (2026-08-25)

`render_notes_hook::active_command_list()` (`state+0x68` index →
`state+0x40+idx*8`) is the ONLY verified-safe command-list append surface.
An overlay-draw experiment that walked ALL 9 slots and appended the menu's
background block to every valid-looking list (null checks + bump-invariant
gate passed!) crashed in-engine within seconds — non-active slots can hold
lists the engine is concurrently consuming or resetting, and field reads
on a torn list pass plausibility gates while still being garbage. If a
feature needs to reach a NON-active layer's list, that's new RE (find the
layer walk/composition), not a loop over the table.

Two adjacent facts from the same session (mod-menu animated backgrounds):
- BmpString wrappers call the hooked `wrapper_render` only while DIRTY
  (`render_state+0x68` byte); static text is served from a cached path.
  A widget can self-sustain a per-frame render chain by re-setting its
  dirty flag POST-original (the render pass clears it — a pre-original
  write is clobbered).
- WHICH list is active at a wrapper's rasterization is NOT the layer the
  wrapper's display quads composite in — an emission tied to the menu's
  own anchor wrapper landed in a list composed BELOW the attract movie
  even though the menu text draws above it. Rasterization time ≠ display
  time.

## Same command list ≠ same z — position within the layer walk decides (2026-08-25)

The mod-menu animated background rendered everywhere EXCEPT two loading
interstitials, with three successive "obvious" mechanisms all disproven by
cabinet evidence (arena wipe, list switch, scissor/RT mismatch). Root
cause: the emission appended at the widget layer's SEGMENT START, and on
loading screens the full-screen loading art itself renders through the
WIDGET layer's own wrapper walk (the layer register boot-installs BM2D
group wrappers into the same managers the DLL's widgets use) — burying a
segment-start quad while later-registered widgets stay visible. Getting
"into the right layer's list" is only half the job; z within the layer =
position within the walk. The fix is an IDENTITY-GATED anchor: emit only
at a menu-owned anchor wrapper's own `wrapper_render` (created first in
the menu's allocation), never via per-(list,frame) dedup — the dedup
variant let an earlier game wrapper claim the emission below the art.

Diagnostic craft from the same session:
- A per-frame arena reset only rewinds size/write — LAST frame's record
  chain stays readable at emission time. A bounded tag-size chain dump of
  the stale bytes is a complete picture of what the layer drew and in
  what order, for one INFO line per second.
- First-8-bytes "survival probes" can COLLIDE: the layer walk's own first
  record (`07:14`, canvas 1280.0) is byte-identical to our block's
  `set_context_2d` head. Compare full chains, not sentinels.
- When a draw is provably in the consumed list but invisible, split the
  hypothesis space with cheap live tests before RE: navigate the UI on
  the broken screen (live vs frozen presentation), re-bind to program 0
  with a plain quad (shader-specific vs draw-path), strip one state
  record at a time. Each test killed a whole theory class in one run.

## Multi-needle AOB scanning: aho-corasick find_iter is NON-OVERLAPPING across patterns (2026-08-30)

`scan_patterns_batch` built ONE aho-corasick automaton over every
signature's literal run and iterated with `find_iter` — which yields
non-overlapping matches across the WHOLE automaton, so one signature's
needle hit was consumed by a DIFFERENT signature's earlier-ending hit over
shared bytes. Function prologues are near-identical across MSVC builds
(`40 55 41 54 41 55 41 56 41 57`-class idioms), making silent collisions
routine: `graph_tab_rebuild` scanned "not found" while its bytes sat in
the DLL. Fixed with `find_overlapping_iter` in all three scanner paths
(single, all-matches, batch); a host repro over the real DLL bytes plus
all ~110 signature patterns pinned it. HABITS: (1) byte-verify every new
AOB against the CABINET DLL FILE (`$INSTALL/modules/gamemdx.dll`), not
just Ghidra — Ghidra search doesn't use your scanner; (2) when a
signature that "must" match doesn't, suspect the scanner before the
pattern.

## Raw vtable slot reads: keep the pointer type and the offset unit together (2026-08-30)

`vtable.add(0x98 / 8)` on a `*const u8` advanced 19 BYTES (mid-slot read →
wild call → crash at the first combo repaint). Either keep `*const u8`
and offset in BYTES (`.add(0x98)`), or cast to `*const usize` and offset
in SLOTS (`.add(0x98 / 8)`); mixing the conventions is one keystroke
away. A phase-logged bisect build (bracket each sub-step of the FIRST
event only) pinned it in one deploy cycle — cheap and reusable.

## MSVC vector<string> elements are 0x28-stride — never re-derive game ABI structs (2026-08-30)

The game's `std::string` as a VECTOR ELEMENT is 16-byte SSO union + u64
len + u64 cap + **8 bytes trailing pad** (0x28). A hand-re-derived
0x20-stride array read as ZERO elements when game code walked it at its
own stride (blank glyph row on cabinet; music_wheel had hit the same
layout in 2026-08). Cabinet-proven ABI layouts now live in
`core/msvc.rs` (`MsvcString`/`MsvcVec<T>`/`SharedPtrPair`) — copy from
there, never re-derive. Related: `GameString::set` clamps >15-byte SSO
names to empty instead of panicking — hook paths must not panic over art
naming mistakes.

## Ride the game's own helper MID-CALL instead of replicating its layout (2026-08-30)

The s-marvelous results surfaces (Steps 7–9) added native-looking UI with
ZERO layout math by detouring the game's own populate/build functions and
CALLING ITS OWN HELPERS with mod data: the row-write helper pushes a
widget into the tab's own vector (game owns layout + destruction); the
chart-append fn deep-copies a stack-local series (the color functor's
vftable captured LIVE from the incoming argument before the original
consumes it); the legend fn re-called with the still-live stack ctx
advances the cursor for us. When a stock call site provides exactly the
side effect needed, injecting AROUND it (pre/post-original with the same
arguments' machinery) beats reimplementing the widget pipeline.

## AP2/AFP engine invariants (s-marvelous Steps 2–9, all cabinet-caught)

1. Label tables are BINARY-SEARCHED by name (libafp) — store name-sorted;
   bemaniutils scans linearly and cannot catch a violation (the
   serializer now sorts on write).
2. Object id doubles as the object's DEATH FRAME: the frame executor's
   catch-up only creates when `object_id > target_frame`. Cloned
   placements must shift ids by the frame distance the segment moved.
3. Geos load STRICTLY from the afplist `<geo>` id list at IFS mount — no
   on-demand MD5 fallback; register afplist extensions for new shapes.
4. Several IFS families store texture data PER-IMAGE (`tex/md5(name)`),
   not as atlas blobs — serve per-image PNGs; `mc_load_bitmap` binds by
   texturelist name alone (no geo needed for bitmap-loaded art).
5. Templates carry label sets in MULTIPLE sections (root + inner sprite,
   "dual timeline") — clone into EVERY section carrying the label; and
   in result_root the label section and the DICTIONARY are split (label
   in a nested sprite, definitions in root) — sprite closures must be
   SEGMENT-SCOPED and DOWNWARD or they absorb the scene.
6. `mc_op(0xF09)`'s internal label-lookup failure is SWALLOWED (returns
   success) — pre-check with the 0x1012 label→frame lookup when you need
   an observable; `0xF08` numeric seeks CLAMP on outer wrapper mcs whose
   total reads as 1.
7. Looping segments end in a `gotoAndPlay(<label>)` DoAction — a cloned
   segment must retarget the bytecode's string-table entry or it loops
   back into the STOCK segment (DoAction data: FF sentinel, flags&1 ⇒
   u16 count @+2, u16 LE string-table offsets @+4; match entries by
   TARGET STRING, not offset).
8. Dev harness legs must exercise the DLL's ACTUAL code path (shared fn,
   extracted tables) — a parallel reimplementation validated a resolver
   the DLL didn't have (deploy #3).

## Per-side UI mutators can hide a "caller is the editing side" assumption (2026-08-31)

`options_scroll::reapply_mask_for_side(side)` force-writes the Mods-tab
(Page6) scroll window's `+0xB8` visibility bytes for `side`. Its only
historical caller was the native-menu press path — always the EDITING
side, which by construction is VIEWING the Mods tab — so the function
never needed a tab check. The SONG SPEED versus mirror added the first
CROSS-SIDE caller (remask the OTHER side after mirroring a parent
value), and the hidden assumption broke instantly on the cabinet: with
P2 on any non-Mods tab, the call unmasked a 7-row block of mod rows over
P2's current tab's native layout (the same corruption class as the old
shared tab latch — see the `ACTIVE_TAB` doc in options_scroll.rs).

Fix: gate the function itself (`active_tab_for_side(side) != 6` ⇒
no-op), not the callers. No catch-up pass is needed — every tab
switch/form open runs the filter pass, which rebuilds visibility from
live registry state (`hide_show_when_excluded` evaluates ShowWhen at
filter time), so a value mirrored while the side was elsewhere displays
correctly when that side arrives at the tab.

General rule: before calling a per-side UI mutator from a NEW context
(especially for the non-editing side), check what its existing callers
implicitly guarantee — "runs only while that side views tab X" is easy
to encode nowhere and violate silently.

## A ported patch's AOB can silently land in the wrong function — trust the LIVE bytes over the docs (2026-09-01)

The pacemaker→ms-error "exact 0 renders no digit" bug resisted three
diagnostic rewrites and a full static RE of the render case, because
static analysis was performed against the ON-DISK image while the
RUNNING process had been altered by an UNRELATED mod: real-speed-fix's
ported "logf guard" (R15/R16 from the original hex-edit modpack, whose
research notes attributed the site to "the scroll-speed display
function"). The anchor AOB actually matches — uniquely, on all four
attested builds — the log10f call INSIDE the pacemaker 0x1036 case, and
its single-byte JMP-displacement rewrite rerouted the zero branch
through the log path with a stale XMM6, collapsing the sign slot onto
the digit slot.

What finally cracked it (in order of decisiveness):

1. **CE non-breaking register captures** on the live process: two
   register values (R13=0, R9D=1) that were IMPOSSIBLE from the static
   listing (only a JMP sits between `LEA R13D,[RSI+1]` and the reader)
   — an impossible register state is a proof of altered control flow,
   not a mystery to theorize around.
2. **Diffing runtime bytes against Ghidra**: `EB 37` live vs `EB 48` on
   disk at the zero-branch JMP. The `0x37` was grep-able to
   `R15_PATCHED` in our own source.

General rules:
- When runtime behavior contradicts a verified static listing, diff the
  LIVE bytes of the whole affected region against the image FIRST —
  before any more decompilation or visual experiments. Every mod patch
  in this DLL (and any coexisting hex-edit) is a suspect.
- When porting someone else's binary patches, never trust their notes'
  function attribution: re-derive what function each AOB actually lands
  in (Ghidra `get_function_by_address` on every build) and read the
  surrounding code until the patch's MECHANISM is understood. R15/R16
  were ported faithfully but understood by nobody — the guard protected
  a call that can never receive 0, and the jump rewrite actively broke
  a working zero branch.
- Non-breaking hardware breakpoints (CE `set_breakpoint` with register
  capture) are cheap and game-safe even mid-song; prefer them over
  in-DLL diagnostic builds for register-level questions — one deploy
  cycle vs zero.

## Per-side option values OUTLIVE the player — gate cabinet-wide effects on ENTERED sides (2026-09-01)

**Symptom:** the "Autoplay Enabled" watermark bounced over a solo P1 play
whose autoplay was OFF.

**Cause:** the JSON cache primes BOTH sides' `PersistMode::Full` values at
boot (`Autoplay: side=0 ON` / `side=1 ON` from a previous 2P test), and a
profile load only overwrites the side that carded in. P2 never entered, so
`AUTOPLAY_ENABLED[1]` stayed at the stale cached `1`, and the watermark
armed on a plain `p1 || p2`. Autoplay itself was unaffected (no P2
GamePlayActor ⇒ the per-actor judge swap never fires) — only the derived
cabinet-wide consumer misread it.

Rule: any consumer that folds BOTH sides' option values into one
cabinet-wide decision (watermarks, announcer mute, premium-free freeze,
versus mirrors, S-Marvelous arming…) must restrict to
`stage_records::side_entered(side)` sides — a non-entered side's value is
whatever the last session left in `mod-config.json`. Decide the
unavailable-entered-state fallback per feature (autoplay's watermark fails
toward SHOWING; announcer_mute falls back to `p1 || p2`).

## Strict format parsers must be validated against the WHOLE local corpus, not fixtures (2026-09-02)

**Symptom:** field report — SONG SPEED did nothing for "specific songs"
(Neutrino, A4A, Daisycutter, rhyze…); every other song rate-shifted fine.
The log showed the preview binding refused `UnsupportedProfile` with
`InvalidSegment { index: 3, field: "order or length" }` for `acef.xwb` /
`neut.xwb`.

**Cause:** the XWB song-bank profile (`core/xact/xwb.rs`) hard-required the
segment-3 entry-name table (2×64 bytes, flags `0x0009_0001`) and derived the
main/preview identity from the names. 33 stock World song banks were built
WITHOUT `WAVEBANK_FLAGS_ENTRYNAMES` (flags `0x0008_0001`, segment 3 = 0/0).
The engine never needed the names (the XSB references waves by index), so
the songs play fine stock and the refusal is silent apart from the WARN.
The fixtures were all "named", so host tests could not see it (the same
"fixtures cleaner than real data" trap as the 2026-08-10 HeaderSynth
refusal).

Rules:
- Any new strict parser of a game format gets a one-off sweep over EVERY
  instance in `$DDR_WORLD_INSTALL` before it ships (a throwaway `#[path]`
  harness mounting `core/xact` takes minutes — `cargo test` can't run on
  the ARM host, but the pure modules can). Keep the sweep result in the
  research doc; it's how the 33 affected codes were named in the report.
- Optional-by-spec sections (XACT flags gate the seek table AND the entry
  names) must be optional in the parser too; validate the flag ↔ segment
  consistency instead of assuming one shape.
- Identity should come from structure the ENGINE relies on (index /
  duration), not cosmetic metadata (friendly names).
- The same sweep surfaced a second silent class — 10 DDR-era previews with
  103–137-byte ADPCM tails refused by a `{0,138,139}` whitelist — fixed in
  the same pass (any ignored tail is legal; the duration↔complete-blocks
  equation is the real guard), and a third — `goru` (GOLD RUSH) is a
  4-ENTRY bank (`goru_cs`/`goru`/`goru_ac`/`goru_s`; the cues gamemdx
  requests map to waves 1 and 3) that the 2-entry profile refused
  outright; generalized to 2..=8 entries with every non-target entry
  served verbatim. Sweep after all three: 1456/1456 real song banks parse
  and plan (the rest are PNG placeholders in the stock dump and `_c`
  course banks). See `docs/xact_streaming_research.md` §7.
- Don't trust the packaged `musicdb.xml` for "is this song selectable":
  its `diffLv 255` placeholders are overwritten by the server. Ask the
  maintainer / check the game.

## A signature that hits on every build can still be wrong on half of them (2026-09-03)

**Symptom:** none reported yet — this was the proactive sweep after the
2026-09-03 field fixes. The offline harness (`scripts/validate_signatures.sh`,
the DLL's REAL resolver over PE-mapped copies of all four builds) said every
name resolves everywhere. The post-match shape diff
(`scripts/sig_harness/shape_diff.py`) then showed 60-odd signatures whose
instruction stream diverges within 0x200 bytes of the match on 20250805 /
20260224, and the consumer review found three functional breaks hiding
behind "green" AOBs:

- `GamePlayActor` fields ≥ `+0x208` are 8 bytes LOWER on the old builds.
  Three consumers hardcoded the 2026 values (`real_speed` `+0x290..`,
  `song_reset` `+0x2A0..+0x2B8`, `quick_restart_or_fail` `+0x2B7/+0x2B8`)
  and every one of their anchor signatures matched fine — they were
  writing into neighbouring fields.
- `ShutterActor` kind fields `+0x310/+0x314` are `+0x2E0/+0x2E4` on the old
  builds and the stage panel is kind 1 not 3. The range checks turned a
  wrong read into "fall back silently", so the fast path had simply never
  worked there.
- The music-DB entry `hasChart` vslot `+0x70` is `+0x58` on the old builds;
  `+0x70` there is `isShock` with the SAME argument shape — no crash, wrong
  boolean.

Rules:
- **Uniqueness ≠ compatibility.** An AOB proves the literal prefix exists.
  Every `match+N` read, every hardcoded struct offset a consumer learned
  from the instructions around the match, is a separate cross-build claim
  that needs its own evidence. Run `shape_diff.py` after any signature or
  consumer-offset change and read the consumers of every divergent
  signature.
- **Derive layouts from the ctor's seed block, not from a decompile of one
  build.** A ctor that stores known immediates (1.0f, 100, -1) at the
  fields you care about is an oracle: decode the stores after a unique
  anchor, then demand each seed immediate at the predicted displacement
  exactly once (`derive_gameplay_actor_layout`). Decode stores with a
  register-agnostic ModRM/SIB walk — the same ctor keeps the actor in
  `RDI` on one build and `R12` (SIB-encoded) on another.
- **"Same argument shape, different function" is the nastiest vtable
  drift.** When a consumer calls a vslot it hardcoded, find the site where
  the GAME calls the same method and take the disp8 from there
  (`entry_has_chart_vslot`), because a wrong slot with a compatible
  signature returns garbage instead of crashing.
- **Publish non-address derivations through `publish_value`.** Offsets,
  vslots and kind ids ride the same `resolved` map as `base + value`, so
  the boot log and the harness report show them (`name (derived) = 0x…`)
  and a wrong value is visible in a user's `log.txt` without a repro.
- **Range checks that turn "wrong layout" into "fallback" hide the bug.**
  quick_restart's shutter reads were range-validated (good — no crash) but
  the only trace of the old-build miss was a per-trigger INFO line. Every
  layout-dependent path needs a derivation whose ABSENCE is a one-shot
  boot WARN naming the build-dependent thing it couldn't find.
- The same review caught a build-INDEPENDENT dead diagnostic: the
  `result_commit` skip-offset decoder read +48/+51 where the instruction
  sits at +56/+59, so its opcode check failed on every build and the tap
  never armed. Documented offsets in a pattern comment are a claim too —
  the shape-diff dump (or `python3 + pefile` on the raw DLL) settles them
  in seconds.

## A derivation that fails CLOSED on every build looks exactly like "the feature is off" (2026-09-03)

**Symptom:** regression testing on 20260721 — pinpad 0-0-0 on the SMX touch
overlay no longer opened the mod menu. One WARN in `log.txt`: `could not
derive the arkMDXIO vtable slots from the export wrappers -- injection
detours NOT installed`.

**Cause:** commit `475d735` replaced the hardcoded arkMDXIO vtable slots
with a derivation from the `arkMDXGet*` export wrappers, validated on the
20250805 build the report came from. The helper accepted only a `41` REX
byte before `FF /2|/4`, but `arkMDXGet10Key` TAIL-JUMPS (`49 FF A2 d32`,
REX.WB). The 10-key slot therefore never derived, `derive_ark_vtable_slots`
returned `None`, and EVERY injection detour (pinpad pulses, menu bytes,
card-in, stage panels) was withheld — on all three arks, not just the new
one. The old-build validation passed because the crash it targeted (calling
a panel getter through the 4-arg 10-key detour) is also avoided by
installing nothing.

Rules:
- A derivation's fail-closed branch must be exercised as a FAILURE in the
  test, not accepted as a pass: "no crash" and "nothing installed" are
  indistinguishable from the outside. Check the boot log for the `[+]`
  line the derivation should print before calling the fix validated.
- Any x64 `FF /2` / `FF /4` indirect-dispatch matcher must accept every
  REX byte with the relevant extension bit (`(b & 0xF1) == 0x41` for
  REX.B), not the single value seen in one decompile — MSVC emits REX.W on
  tail jumps and not on calls to the same slot.
- Derivations that live outside `signatures.rs` (input_manager's ark
  vtable slots) are invisible to `validate_signatures.sh`. Mirror them in
  `scripts/sig_harness/ark_check.py` (byte-for-byte Python port, run by the
  same script) and KEEP THE PORT IN STEP with the Rust helper.

## Boot ordering

### The game's `Application::onBoot` races our init thread — anything that must intercept a boot-time file open has to install BEFORE the signature scan

**Context (2026-09-03):** A Win7 tester reported the mod menu's animated
backgrounds never rendering. Log: `overlay_draw diag … progs=1` (stock default
container) on every scene, zero `shader_synthesis:` lines, while the mod
cheerfully logged `ShaderFixes: enabled (…; synthesis ran at boot arc-open)`.
`data_mods/shader_fixes/blobs` was intact — synthesis had simply never been
invoked: the game read `data/arc/shader.arc` before the LayeredFS
`avs_fs_open` detour existed.

`DllMain` spawns `init()` on its own thread and the game keeps booting
underneath it. `Application::onBoot` (`FUN_1800020b0` on 20260721) starts
within ms of gamemdx loading and synchronously drains `startup.arc`, then
`shader.arc` (`FUN_1801f2420` — the session's ONLY shader read), then loads
`musicdb.xml`, then `soundbanks.arc`. Our old order was gamemdx wait →
`resolve_all` (127 AOB scans over 19 MB; every MISS is a full-module scan) →
config → `early_apply` → `resolve_derived` → LayeredFS. The dev cabinet's
"~1 s margin" in `docs/shader_replacement_research.md` was one machine's
luck (spice emulation + a slower server round-trip); a real-p4io cabinet with
a LAN server and an older CPU flipped it.

Rules:
- LayeredFS (and anything else that only needs libavs / disk) installs at
  lib.rs step 0b, BEFORE `wait_for_game_module` + `resolve_all`. Never move
  it back below the scan. The scan is the single biggest block of our boot
  and it runs concurrently with the game's first file opens.
- A "the hook already intercepts that open" argument is only race-free if
  the hook is provably installed before the game can reach the open. Check
  the game-side ORDER (log lines are serialized in arrival order across the
  game's AVS log and our OutputDebugString), not the timestamps — spice's
  debughook stamps and the game's AVS clock disagree by minutes.
- Boot-time single-shot interceptions must be self-diagnosing: publish a
  seen/not-seen status (`shader_synthesis::status()`) and WARN when the
  downstream object exists without the interception having happened
  (`overlay_draw::check_shader_arc_race`). A log full of INFO lines and a
  misleading "ran at boot" assertion cost a full round-trip with the tester.
- The 11 `_v1` alternate-signature misses are expected on new builds but
  each costs a full 19 MB scan; if boot-time races reappear, the scan cost
  is the lever (batch scanning / early-out on build fingerprint).

### Nothing on the boot path may scale with installed CONTENT — and under CrossOver every file syscall is ~0.4 ms (2026-10-04)

**Symptom:** with ~540 custom dancers/stages (2.2 GB, 20k files, 2.2k dirs
under `data_mods/custom_models/`) Custom Resolution logged `display init
already ran (screen_w != 0) -- nothing applied this boot` and the splash
appeared ~12 s after launch. Neither feature had changed.

**Measured on the maintainer's CrossOver bottle** (a throwaway Windows bench
exe run with `wine --bottle bemani`, CWD = the game's `contents/`):

| operation | cost |
|---|---|
| `fs::read_dir` of one directory (enumerate + close) | ~0.43 ms |
| `DirEntry::metadata()` / `file_type()` during that enumeration | ~free (FindNextFile already returned size + mtime) |
| `fs::metadata(path)` (open + query + close) | ~0.40 ms |
| `Path::is_file()` | ~0.39 ms |
| small `fs::read` (16-byte sidecar) | ~0.36 ms |
| 64 KiB prefix read of an arc | ~0.49 ms |

Two linear costs had crept in: LayeredFS's step-0b mod-path index walked
`custom_models/` (~1 s, ON the race path that ends at `early_apply` — Custom
Resolution's display-init check lost), and the Background Dancers enable
stat'ed all 20k inputs to fingerprint its cache arcs (8.1 s) plus one
`.hashed` read + one `is_file` per model, on the init thread ahead of every
later mod and the splash.

Rules:
- Folders that are not LayeredFS overlays go in `mod_paths::PRIVATE_FOLDERS`
  (never indexed). Anything that walks user content runs after
  `early_apply` (`custom_scan::prefetch`), never before.
- Budget per DIRECTORY, not per file: take mtimes/sizes from the listing you
  already did (`CacheHasher::add_stamped`), never `fs::metadata` per file;
  keep one index file instead of N sidecar reads (`scan_index.rs`); confirm
  cache-file existence from one listing of the cache dir, not N `is_file`.
- `DirEntry::metadata` mtimes == `fs::metadata` mtimes under Wine (verified
  0 mismatches over 19,993 files), so switching is fingerprint-compatible.
- Benchmark filesystem patterns under CrossOver before assuming a walk is
  cheap — host-side timings of the same code say nothing about wineserver
  round trips.

## 2026-09-03 — `musicdb.merged.xml` fragments do NOT reach the game's music DB

While setting up the Split SSQ Auto-Discovery cabinet test (a cloned song
`zzzt` injected via `data_mods/<mod>/gamedata/musicdb.merged.xml`), the boot
log showed the DLL's own crawl seeing the fragment (`judgement_offsets:
musicdb crawl found 1470 song(s) (1 fragment file(s))`) but NO `LayeredFS:
merging XML for gamedata/musicdb.xml` line, no `can't load original` WARN, and
the game never asked the SSQ builder about `zzzt`. Ghidra: the music DB loader
(`FUN_1801b71e0` on 20260721, `music::createList`) does NOT `avs_fs_open`
`/data/gamedata/musicdb.xml` — it registers the path with the FileManager
(`FUN_1801fef30`) and reads the buffer the manager serves out of the already
resident `startup.arc` (ARC alt-load provider); no hooked AVS open/lstat ever
carries that path, so the `.merged.xml` machinery never runs for it.

Rules:
- To ADD/override music-DB entries the working mechanism is the startup.arc
  OVERLAY: `data_mods/<mod>/arc/startup_arc/data/gamedata/musicdb.xml` (full
  file; `arc_handler` repacks the arc into `_cache/arc/startup.arc`, proven by
  shader.arc). The `gamedata/musicdb.merged.xml` fragment convention only feeds
  our own disk crawls (`per_song_judgement_offsets::bootstrap`); don't tell
  operators it adds songs. (Treat the same as suspect for `coursedb.xml` /
  `license.xml` — same loader shape.)
- "The LayeredFS hook already sees that file" needs a log line proving it for
  files that live INSIDE an arc the FileManager holds resident. Loose files
  (SSQs, XWBs) are AVS-opened; arc members are not.
- `scripts/setup_split_ssq_test.sh` is the reusable clone-a-song fixture
  (equal-length basename byte-rename of XSB/XWB/jacket-arc + startup.arc
  overlay).

## 2026-09-03 — An identity gate can't protect a dereference it hasn't done yet (song-speed edit crash on 20260224)

A tester on `MDX:J:A:A:2026022400` edited SONG SPEED at song select and the
game hard-faulted in the DLL (`cmp [rax], rsi` with `rax=0x10008522c0ba6d50`,
`rsi` = the derived `selectmusic_view_vftable`; Windows reports a non-canonical
access as fault address `0xffffffffffffffff`). The preview live-edit restart
walked `TS → *(TS+0x58) → *(child+0xB8)` and compared `*view` against the View
vftable. `0xB8` was a hardcoded constant; the field is `+0x90` through 20260324
and `+0xB8` from 20260421 — a DIFFERENT boundary from the GamePlayActor /
ShutterActor 20260224→20260324 shift. `child+0xB8` on the old layout is some
unrelated qword, so the "fail-closed" identity gate faulted on the read the
gate itself needed.

Why the four-build sweep didn't catch it: the read is a consumer-side offset
into the PARENT object, outside any signature's disassembly window, so neither
`report.py` nor `shape_diff.py` had anything to compare (the View's INTERNAL
`+0xC8` IS literal in the ctor AOB and was fine). The research doc's claim
"layout drift fails the walk closed via the vftable identities" was true only
for drift that still hands you a valid pointer.

Rules:
- A vftable identity gate protects the caller only AFTER a successful read.
  Any pointer read out of a game object at an offset no AOB pins must be
  probed (`memory::is_readable(ptr, len)` — VirtualQuery, rejects null,
  non-canonical, uncommitted, PAGE_NOACCESS/GUARD) BEFORE `*ptr`. Surface the
  probe failure as its own decline class with a latched WARN (it means "wrong
  struct offset for this build", which is actionable), separate from a clean
  identity mismatch.
- Offsets into a PARENT object that the AOB'd ctor only returns INTO are
  build-dependent candidates by default. Derive them from the ctor's CALL
  site (`xrefs_to(ctor)` → exactly one site → decode the `MOV [reg+disp32],RAX`
  store right after it → `publish_value`), the `player_option_offset`
  convention, so they show in the boot log and the offline sweep
  (`selectmusic_view_child_offset (derived) = 0x90/0x90/0xB8/0xB8`).
- When a walk grows a derived offset, make it an all-or-nothing input of the
  same `init_*` gate as the vftables (`preview::init_restart` is now six
  inputs) so a miss disarms only the dependent half with one WARN.
- Audit trigger: grep the crate for `const \w+_OFFSET: usize = 0x` in
  services/mods whose target object is NOT the AOB'd object itself — each is
  a candidate for the same class of bug.

## 2026-09-07 — spice2x's `debughook` attaches AFTER our early init on some boots; a caught panic can silently drop an injected texture

Two unrelated log findings from the Custom Resolution checkpoints, both about
"the log lied by omission":

1. **Early-apply lines can be missing from `log.txt` without any bug.** spice2x
   installs its `OutputDebugString` capture (`I:debughook: attaching...`) on the
   loader thread while our DLL's init thread is already running; on three of
   four 4K boots every `[DDR-Hook]` line up to mid-`resolve_derived` (signature
   summary, SongLimit/FpsUnlock/CustomResolution `early_apply` INFO+WARN) was
   never captured. The level tag is irrelevant — `[WARN]` lines from the same
   boot ARE in the file. Rule: any boot-time patch/detour that a cabinet report
   needs to confirm must ALSO be re-stated in a late line — `enable()`/`init`
   run after the attach (custom_resolution's `boot state -- …` summary). Read the
   `debughook: attached` line number before concluding "X didn't run".
2. **A `catch_unwind` in a hot hook turns a real bug into a one-line WARN.**
   `LayeredFS: panic in avs_fs_open hook — serving original file` preceded by a
   `PANIC at texpresso …/lib.rs:295 assertion failed: output.len() >=
   compressed_size` = `ifs_textures::cache_texture` encoded the atlas-PADDED
   buffer with the PNG's PRE-padding dims (row stride wrong; DXT5 output
   under-allocated for non-4-aligned PNGs). Every padded DXT5 injection had been
   dropping back to the stock texture (S-Marvelous `scene_result` sheet). Fix:
   rebind `width/height` from the image actually encoded; size the DXT5 buffer
   with `Format::compressed_size`. Rule: grep new logs for `PANIC` first — the
   panic hook's ERROR line is the only trace, and the follow-up WARN reads like
   a benign fallback.

## 2026-09-07 — Anything that skips the stage bump inherits the stale-record bug (quick-fail score spoofing)

Field report: quick-fail song X on a hard difficulty during the READY panel,
re-pick X on an easy one, play it — the score uploads under the HARD
difficulty. It was `docs/premium_free_stale_record_bug.md` verbatim, reached
without the freeze: the skip-results quick fail jumps straight to the select
loader and skips `createNextSequence` case 0x20 (the stage bump = the
`premium_free_stage_inc` site), so the next song reuses `record[stage]`. The
game's commit only re-prepares `(mcode, diff)` behind `new_mcode !=
rec->mcode`, while the difficulty CURSOR writes the display field `PW+0x5C`
unconditionally — and `PW+0x5C` is what the stage loader feeds the DPS, i.e.
the chart that actually LOADS. Two writers, one guard, and every downstream
consumer (result commit, save marshal, READY panel) trusts the guarded one.

The READY-window detail in the report was a red herring for the mechanism
(it is just the fastest repro loop); mid-song quick fails take the identical
path. Verified in Ghidra on 20260825 in ~10 calls: cursor handler
`FUN_18010f2c0` → `FUN_1800fcc70` (`PW+0x5C`), commit `FUN_1800fdc90`
(guard), loader case 0x1d → `FUN_1801e89b0` (reads `PW+0x5C`) →
`DancePlaySequence::onSetup` → `build_ssq_path`.

Rules:
- **The stage bump is a save-integrity boundary, not a cosmetic counter.**
  Any exit that lands on song select without passing 0-idx 31 (quick fail
  skip-results, quick logout's tail does pass 32→35 — fine, premium_free's
  NOP) MUST virginise `record[stage_counter]` for BOTH sides at the next
  SONG_SELECT entry (`mcode = -1` — the marshal's skip key and the vanilla
  "virgin during selection" invariant), and REFUSE the skip when
  `stage_records` can't resolve the pointers. `premium_free` and
  `quick_restart_or_fail` now both do this; a third skipper should call the
  same shape.
- Time the write at SONG_SELECT entry, never at the gesture: the fallback
  fail shape still runs the natural song-end machinery (result commit +
  local score-DB update key off the record header) before the redirect.
- Arm the latch BEFORE the `finish` call and disarm on refusal — `finish`
  re-enters the scene hook synchronously, so a latch set after it returns
  misses the very scene entry it was meant for.
- When two game writers feed "the same" logical value (display field vs
  record field) under different guards, list every consumer of each before
  declaring a mod's exit path safe; the visible symptom ("READY panel shows
  the old difficulty") was the record's face, not the display field's.

## Widget z = render-list order, and lazy allocation makes it a race (2026-09-07)

The PUS stats block painted OVER the open mod menu, and the training strip
painted over the stats block. Cause: DLL widgets append to the tail of the
game's widget render list at creation, nodes are never reclaimed, and every
mod allocates LAZILY at a different moment (menu on first open, PUS and the
strip at gameplay entry / texture resolve) — so cross-mod stacking was
"whoever allocated last is on top". Fix: `widget_renderer::bring_to_front(
&[wrappers])` relinks existing nodes to the tail in place (order-preserving,
no pool node consumed, render thread only). Rules:

- The mod menu calls `render::raise_to_top` on EVERY open — it is the one
  surface that must be above all mod-owned widgets, and re-raising is O(list).
- A gameplay HUD that must beat another HUD raises itself ONCE per song at
  its first show (after the other's lazy allocation has had its chance), and
  NEVER while `mod_menu::is_open()`.
- `TextWidget::render_wrapper()` (the `agcs::BmpString` wrapper, recorded at
  creation via `with_wrapper`) / `ImageWidget::render_wrapper()` (the sprite
  is its own wrapper) are the node identities; `node+0x10` holds the wrapper.
- Do not "fix" z by destroy+recreate — that burns pool nodes for the same
  effect.

## 2026-09-09 — `SoundBank::Play` returns BEFORE the voice exists; a "synchronous" identity read is one voice stale

**Context:** the assist-tick alignment in `gameplay_timing_fixes::tick_align`
read `engine::aux_voice_generation()` right after `assist_tick`'s commit
(`stop` → `rewrite` → `Play`) to learn which voice generation to wait for. The
first tick song of a fresh process read **0** ("voice not identified") and
skipped alignment; the second song happened to read the right value. Same code,
same call order — a race, not a broken chain.

**Why:** XACT's `SoundBank::Play` enqueues; the engine's in-memory wave
submission (`0x419DB0`, where `on_voice_start` walks the wave to its cue/bank
and source node) runs on the notify pump, typically a few ms LATER. Anything
that "just played a cue" cannot assume the engine has seen it yet. (The
streaming path `0x25ED0` has the same shape.)

**Rules:**

- Never decide at commit. Arm a waiter with the pre-commit value as a LOWER
  bound (`generation_floor`) and recognise the onset by invariants that a
  stale onset cannot satisfy — here `generation ≥ floor`, same frame epoch,
  and `F0_tick ≥ F0_song` (a tick voice always starts after the song it
  belongs to; the previous segment's onset has a smaller F0).
- Make the timeout WARN name every gate it evaluated (clock active, aux gen vs
  floor, aux/song onset gen/F0/epoch). A field log then pinpoints the miss
  without a repro round-trip.

**Related, same run:** the alignment measured a **+18.6 ms** correction on the
first tick song — far outside the ±5 ms pass-phase model. It was REAL, not
over-correction: the first commit of a process registers the 28.9 MB tick bank
(`CreateInMemoryWaveBank` + `CreateSoundBank`) and every commit memcpys the
full segment, so the game thread stalled ~19 ms between the frame's `T` and
the `Play` the commit math assumes happened "at `T`". The per-frame CSV showed
13 game ticks over 31.8 ms of wall on that frame. Lesson: when a measured
correction exceeds the model, cross-check against the frame timeline before
"fixing" the measurement — a synchronous engine call inside the hot path is a
timing error the stock game was silently shipping. (Optional polish noted in
`progress.md`: register the bank at song build, extent-limit the rewrite.)

**Also:** `synthesize_track_at_samples` used to mix + encode the full 1200 s
capacity (52.9 M samples, ~2.9 s). MS-ADPCM blocks are self-contained, so
encoding through the last clap and padding with `adpcm::silence_block()` is
byte-identical (harness-proven) and ~10× faster — and it moved the tick commit
from ~2.5 s INTO every chart to before chart time 0. If a fixed-capacity buffer
is mostly silence, encode the extent and pad; never pay for the capacity.

## 2026-09-09 — A boot-only mod's `is_active` must be CAPABILITY, or the menu toggle un-persists itself

A tester picked 1080p from the 0-0-0 menu, restarted, and got 720p — repeatedly.
The RESOLUTION row's `persist()` was fine (`save_json_key("resolution", …)`
wrote the section). What broke the toggle was the OTHER file write on the same
path: `ModRegistry::enable` records `entry.enabled = mod.is_active()` after
`enable()`, and Custom Resolution's `is_active` returned `applied` — "a
non-stock plan landed THIS boot". On a fresh install the mod is OFF in config
(or ON at stock 720p), so `applied == false`, the registry recorded the ON
toggle as "enabled but self-disabled (inactive) — recorded as off", and the
mod-menu's `toggle_registry_mod` then persisted `enabled` for EVERY mod from a
fresh `get_entries()` read — writing `mods["custom-resolution"] = false` back to
`mod-config.json`. Any later toggle of any mod repeated the write. The
resolution row itself was hidden most of the time too (rows are children of an
`enabled` toggle), so the tester could only ever edit the JSON by hand.

`gameplay-timing-fixes` had the identical shape (`active = false` in its
"seams not installed this launch" branch), just not yet reported.

**Rules:**

- `is_active()` answers "CAN this mod work on this build" (its load-bearing
  sites resolved), never "did its effect land this boot". A boot-only mod
  turned ON from the menu is ACTIVE with effect-next-launch. Resolve
  capability in `init` (which runs even when `early_apply` was skipped) —
  `fps_unlock::patch_site` was already the model; `custom_resolution::capable`
  and `gameplay_timing_fixes::armed_next_launch` now follow it.
- The registry tracks operator INTENT (`requested`) separately from effective
  state (`enabled`); `save_mod_states` persists `requested`. A self-disabled
  mod may render `[OFF]`, but the operator's toggle must survive in the config.
- When a "setting doesn't persist" report arrives for a child row, check the
  PARENT toggle's config write first — `save_mod_states` rewrites the whole
  `mods` map from live registry state on every toggle of any mod.

## Same `std::function` shape, different capture layout per lambda family (2026-09-10)

The results GraphTab's chart appends all take the same 0x20-byte MSVC
`std::function` callable `{impl vft, 8 capture bytes, pad, impl_ptr}`, and the
Step-8 judge-page injection rightly treated "capture the live vft, put our rgba
at +0x8" as the recipe. The TIMING page's colour functors are a different lambda
family: their impl is `cdfd0(rgba@+0xC, 0, 0, SHIFT)` with the HSV value-shift
baked into each lambda's CODE, so (a) rgba lives at **+0xC**, +0x8 is stale
stack from the stock caller, and (b) only the shift-0 (GREAT) lambdas render a
colour as-is — cloning the PERFECT lambda's vft would have tinted our band.

**Rule:** a vftable captured from a game callable only tells you the *shape*
of the object, not what the impl reads from it. Before reusing a captured vft
with your own captures, decompile that vft's call impl (slot with the
`(uint,double,double)` signature) and confirm which capture bytes it consumes
and whether it post-processes them. `ColorCallable::judge` / `::timing` in
`results_graph.rs` encode the two layouts.

## Two receptor-flash systems; Marvelous only has one of them (2026-09-10)

"The receptor flashes a different colour per judgement" is true, but the
mechanism is split: the coloured burst (yellow Perfect / green Great / blue
Good) is a `screen::JudgeEffectRenderer` sprite record whose RGB is computed
per TYPE at draw time (`FUN_180028d20`), and `judgeNotes` pushes one for grades
**1/2/3 only** (`0x18005F560` — grade 0 falls through the `dec/jz` ladder). The
white Marvelous flash is a different object entirely: the per-panel BM2D
`dance_effect` clip playing `in_marvelous` — a GREYSCALE `dance_effect_bomb`
drawn additively. Perfect ALSO plays that clip (`in_perfect`, same white art at
half the scale) under its yellow burst — which the maintainer only noticed from
footage after the first violet build ("I didn't realize Perfect has a flash
too"); the template dump had said so all along. Read the template dump for
EVERY grade before describing what "stock" does. Reading only the RE notes' "receptor
flash = dance_effect, no colour ops" would have sent the work into an AP2 clone
+ new art; reading only the shader notes ("PS multiplies by vertex colour")
would have sent it into a burst-colour rewrite that never fires for Marvelous.

**Rules:**

- When recolouring a per-grade effect, first enumerate the PUSHERS (who
  creates the record / plays the clip for THIS grade), not just the renderer.
  Two visually merged effects can have disjoint grade sets.
- A greyscale additive texture is a free tint target: `afp_layer_set_color`
  (mult CXFORM) on the layer gives a clean single-hue glow with zero art. But
  the layer colour block PERSISTS across timeline plays — every event that
  can play the clip must re-assert the tint it wants (`receptor.rs` writes
  identity on non-S-Marv events, including the O.K. that follows the yellow
  `in_marvelous_freeze` play in the same `judgeNotes` call).
- Additive blend washes to white on bright backgrounds; the lever is
  SATURATION of the multiplier (green ≈ 0, blue = 1), not darkness — a darker
  multiplier only makes the glow fainter (`0xB05CE0` pastel → `0xA030FF`).

## AP2 PlaceObject scale has THREE encodings in one segment (2026-09-10)

`PlaceObjectView::scale` (flag `0x100`, `<ii>`/1024) is NOT the only scale
form. The live `dance_effect_v3` bomb ramp stores `< 1` values as the compact
flag-`0x40000` `<hh>`/32768 pair (which sits AFTER the rotation origin, not
next to the matrix), `≥ 1` values in the classic form, and EXACTLY 1.0 with no
field at all. An update record's matrix is fully specified per record (absent
component = identity — the ramp is a perfect line through the field-less
frame), whereas absent COLOUR fields persist. Reading only `view().scale`
would have reported `None` for most of the ramp and 1.0 for the identity frame
and led to editing the wrong bytes.

**Rules:** decode scale through `PlaceObject::scale_q15()` / `scale_field()`
(Q15 common unit, all three forms), edit through `set_scale_q15()` (keeps the
record's own encoding; an identity record grows an appended short field only
when no later-ordered field is present). When rescaling a ramp, declare the
stock range and refuse outside it (`ScaleRemap`) — the range check IS the
template-variant gate when nothing external is staged. Always dump the real
template with bemaniutils first and look at the RAW flags per record.

## The panel getter's two u64 out-args are TIMESTAMPS, and every pad timestamp is host-made (2026-09-11)

`arkMDXGetPanel*` → `MdxHWIO` vtable impl
`(this, player, u8* state, u8* trigger, u64* a, u64* b)`: `a`/`b` are the
panel's **press / release timestamps** in the libavs ordinal-45 clock (the
same clock gamemdx stores as `T`), not "4×u16 sensor level blobs". gamemdx's
aggregator passes `&press[btn]`/`&release[btn]` into them and the recorder
stores `press` as the per-button press time that `judgeNotes` turns into
`event = mc − (T − P)`. `input_manager.rs`'s SMX injection fills a zero blob
with `0x00C800C800C800C8` — harmless only because the ark/spice2x always
supplies a nonzero stamp first; if it ever fires for a real press the step
never judges. Correct fill = current ord-45 time (or leave it).

Where those stamps come from: `libacio2!FUN_1800227a0` stamps each 3-byte MDXF
`0x10` poll reply with ord 45 **when the serial thread parses it**; the board
sends no timing at all. Polling is lockstep (one request per node in flight),
the serial thread is a non-blocking poller waking every ~2–3 ms
(`Sleep(2)` auto-update kick + 3 ms event timeout), both pads share one
115200 8N1 link ⇒ ~2–5 ms per sample, ~2–3 ms stamp quantization. Anyone
reasoning about "input polling rate" must start from libacio2's threads, not
from gamemdx (60 Hz read, timestamp-based judge — the frame phase cancels) or
the pad board. Full chain + measurement plan: `docs/input_polling_research.md`.

**Launcher caveat (2026-09-11):** the above is the libacio2 path, which is live
under the stock bootstrap AND under spice2x in *bootstrap mode* (DLL named
explicitly: `spice64 -modules modules arkmdxp4.dll -K …` — naming the DLL
skips the launcher's auto-detect block, which is the only place `attach_io`
is set, so no `acio::attach()`, no `DDRGame::attach()`; that is how
stock-hardware White cabinets run spice2x + this modpack). spice2x in
*emulated-IO mode* (auto-detected, the usual PC setup) IAT-stubs `ac_io_*` by
name across every module — no opt-out flag; `-devicehookdisable` only skips
the CreateFile device hooks — so there libacio2 never runs, a stock MDXF board
is never polled, and press stamps come from rawinput HID events
(`mdxf_poll(true)`, `timeGetTime`). A "faster pad polling" mod has one seam
valid in both modes — the ark's `ac_io_mdxf_*` IAT slots (libacio2 in
bootstrap mode ⇒ take over; spice2x in emulated mode ⇒ stand down). Local
rig for the REAL transport: positional `arkmdxp4.dll` + `-ddr` WITHOUT
`-io`/`-acio` (P4IO faked, ACIO unstubbed) + CrossOver `com2` → pty → MDXF
board emulator (`docs/input_polling_research.md` §7a). Applies to BOTH arks:
`arkmdxp4.dll` (White cabinets) runs the identical MDXF pad path
(`FUN_18008ec10` → `FUN_180091ae0`) and imports the same six `ac_io_*` from
libacio2 by name — the BIO2 ark was just the one analyzed first.

**Firmware lead (2026-09-11):** libacio2 embeds an ACIO firmware-update path
(`micmd_firm.c`) and names the MDXF pad-board images it would flash:
`r8cdl-35a32k13.dat` (Renesas R8C/35A flash loader) + `newfootio100.dat`
(MDXF app firmware v1.00 = the `version 1.0.0, Sep 28 2012` both pads reported
in the first stock-cabinet log). They are opened by BARE name through
`avs_fs_open`; the AVS cwd is `/` for the process lifetime (nothing imports
`avs_fs_chdir`, ordinal 90) and `/` mounts `.` = the `contents\` dir, so the
expected on-disk location is `contents\newfootio100.dat` next to
`spice64.exe`/`bootstrap.exe` — NOT `modules\`/`data\`. The LayeredFS verbose
log proves the relative-path rule live (`./prop/share-config.xml` and
`/prop/ark-config.xml` both resolve to `contents\prop\`). A copy of that file
would answer the sensor-scan-rate question by disassembly. Details:
`docs/input_polling_research.md` §7c/§9a.

## S-Marvelous server upload / S-MFC lamps (2026-09-12, six cabinet deploys)

**Never widen a stock enum on the wire.** The song-select lamp lookups index a
per-TU pointer table (`clearkind → "fc_mfc"…`) by the LOADED clear kind with
NO bounds check; a stock or mod-off client handed `clearkind 11` reads one
slot past the table. New tiers travel in ADDITIVE nodes/fields stock clients
ignore (`/data/s_marv`, `option/smarv_scores`) — stock fields keep their
domain, always.

**Staging-buffer slot ≠ wire field name — read the packet, not the decompile.**
The save marshal's slot fed from `rec+0x270` was taken for the clear kind; the
packet log (`<result>` order `playtime, stagenum, folder, mcode, …, rank,
clearkind`) showed it is `folder` and the wire clear kind is `rec+0x54`. A
node the backend stores verbatim will faithfully persist a misread — the
identity echo + a stock/vs-node value diff in the FIRST packet log is the
cheapest check there is.

**`PlayerWork+0x54` is the COMMITTED song, not the wheel highlight.** Keying a
song-select badge on it "works" exactly as long as you only test the song you
just played. The wheel highlight is the select-music model's
`+highlight_slot` holder (`services/selectmusic_highlight.rs`); and every
visible wheel CARD is its own object drawing its OWN song (`card+0x148`) — a
badge on a per-card refresh must key on that card's holder or the jackets
flip with the cursor.

**One texture family per surface.** "The MFC badge" is three refreshers
(`muca_card_fc_*` jacket, `musi_dif_fc_*` side-info table in a DIFFERENT
package, `muca_dif_fc_*` difficulty-picker) with inlined setters; a detour on
one never fires for the others. When a badge "still shows stock", check which
refresher logged ENTRY before assuming the swap failed — the DifficultyPanel
hook was correct and simply never ran while resting on a song.

**Game-thread `cargo fmt` gotcha for patch scripts:** `cargo fmt` rewraps long
`format!`/`log_*!` calls, so a Python search-and-replace written against your
own freshly written text can miss after the next fmt. Prefer rewriting the
whole function/file, or anchor on identifiers rather than wrapped lines.

**bemani-buddy `cargo fmt`:** during this feature the tree was NOT rustfmt-clean
(a blanket run touched ~58 files, so the agent avoided it); the maintainer then
formatted the whole tree in `4e40eb4`, and `codegen → cargo fmt` is a zero-diff
round trip again. Check `cargo fmt --check` before assuming either state.

## Recolour a game effect by pushing its OWN record, not by tinting the art (2026-09-12)

The S-Marvelous receptor went through three shapes in three days: a violet
CXFORM on the `dance_effect` bomb layer (washed out; needed identity
re-asserts on every other event because the layer colour block persists), an
AP2 retier of the bomb sizes (Marvelous/Perfect shrunk — the maintainer
decided against it once seen), and finally a **`JudgeEffectRenderer` record
pushed through the game's own non-inlined `push(this, u8 lanes, int type)`**
plus a colour override at the shared per-quad fill. The third is
smaller than either of the first two and needed ZERO new detours: the renderer
already owns the clock, lifetime, expansion, rotation and blend.

**Rules:**

- Before tinting or re-authoring art, list the effect renderer's RECORD TYPES
  and which types have a stock pusher. An unused type is a free slot the game
  will animate for you; its draw-time colour formula is then a DISCRIMINATOR
  you can key on at the fill (every stock type has a `/4` channel; anything
  outside the colour switch is greyscale). Read the type CLASSIFICATION as
  well as the switch: type 0 (unused) was greyscale but also in the 150 ms /
  2.0-grow "flash" class and read as too large; a type ≥ 7 is outside BOTH
  classifications — Perfect's geometry with the base colour. Pick the free
  slot whose OTHER properties you also want.
- A non-inlined pusher with a fixed `this` field is worth a signature even
  when the field offset is "obviously" constant — derive the offset from the
  `MOV RCX,[reg+disp32]` before each stock CALL site and require all sites to
  agree (`derive_smarvelous_burst`), so a future layout shift fails closed
  instead of pushing into a stranger's vector.
- When a second mod needs a detour another mod owns (`render_sprite_final`),
  convert the install to a consumer refcount (`acquire/release`, the
  `guideline_hook` shape) rather than adding a second `GenericDetour` or making
  one mod depend on the other's enable state — either may be config-disabled.
- A template dump answers "does this texture ever draw?" — `dance_effect_arrow`
  sits in the atlas but no shape references it; the "arrow-shaped receptor
  flash" was the sprite burst all along. Check shape→texture references before
  assuming a texture's role from its name.

## A 2D-correct render proves nothing about 3D: check where perspective CENTERS come from (2026-09-13)

The custom-resolution mod fed libafp's render callbacks (`get_screen_rect`, the
projection callback, the BM2D ctx rect) the RENDER size, reasoning that the
D3D9 half-pixel correction "must match the render target". Every static screen
was pixel-perfect at 1080p and 4K; only the song-select jacket FLIP was skewed.
Root cause: libafp's Flash `PerspectiveProjection` derives its projection
center and focal length from the AFP STREAM's authored stage size (1280×720 —
`afp_stream_get_info`) but takes the `2/w, 2/h` NDC extents from the
`get_screen_rect` callback. Stage-space center + render-space extents = a
vanishing point at canvas (427,240) and a 2/3 focal length. For `z = 0` the
center term cancels exactly (`x_ndc = 2x/w − 1` whatever the center), so no 2D
test could ever expose it.

**Rules:**

- When an engine has TWO sources for "the screen size" (a stream/asset-authored
  size and a device/callback size), any fix that changes one must audit every
  formula that mixes them — perspective/projection builders first, because
  they are the only place the two enter non-linearly. Test with content that
  has z ≠ 0 (a 3D flip, a rotated card), not just a static screen.
- A matrix "composition" in a callback (`C × P`) is a coordinate-space
  contract: `C` maps back to pixels in ONE unit, `P` expects pixels in ONE
  unit. Write down the unit of every factor before deciding which dimension
  block a load should read. The mod's H1 note ("would double-transform") was
  wrong for exactly this reason — the walker's NDC → `C` → pixels → `P` → NDC
  is the identity in 2D by construction.
- A shared immediate (`0.5f` loaded once into a register and used for scale AND
  translate) cannot be redirected per-use; when the fix leaves a sub-pixel
  residue because of that, quantify it (here 0.75 px at 1080p) and record it
  rather than adding a second mechanism.
- Ghidra: libafp's callback-table thunks (`(*DAT_180245160)(…)`) show up as
  "no callers" until the program is (re)analysed — an empty `get_function_callers`
  on an obviously-used helper means re-run analysis, not that it is dead.

## A game-computed id is a VERDICT, not a data slot: never "repair" its null case (2026-09-16)

The Premium Free ghost cache injected a cached PB ghost whenever the
`GhostActor`'s vector came back empty — `id < 0 || have == 0`. The `have == 0`
arm looked like harmless belt-and-braces for the local-slot copy the frozen
counter breaks. It was not: the ghost-id lookup (`FUN_18001dc90`) is the ONLY
place the player's PACEMAKER TARGET option is consulted (`switch
PlayerWork+0x1328`: 0 own PB → local slot / rival / machine → network / −1 OFF
→ 0), so `id 0 / vec 0` is the game saying "no pacemaker". With TARGET off the
first play of a song found no cache entry (correct by accident) and every
replay injected the PB and raised the visibility byte. Two cabinet runs on
2026-09-01 missed it because the tester's TARGET was on.

**Rules:**

- Before writing a fallback that fires on "the game produced nothing", read
  the producer and enumerate every reason it returns nothing. If any of those
  reasons is a player/operator choice, the null case is a decision to respect,
  not a gap to fill — gate on the game's OWN positive signal (`id < 0` here)
  and let the null case stay null.
- Two failure shapes that look identical at the consumer (`vec == 0`) can have
  opposite meanings; log the discriminating input (the id) in the "no action"
  line so a field log distinguishes them without another repro round-trip.
- Cabinet validation only covers the options the tester had set. When a fix
  keys off a per-player option's OUTPUT, write down which option values were
  exercised, and re-run the negative case (option OFF) explicitly.

## Decode a crash offset against the CABINET'S build, and buffers the engine may free need its header (2026-09-16)

Two Background Dancers deploys (Step 7 #1/#2) faulted at `gamemdx.dll+0x24178`
on every close after a song. Read against the Ghidra program (20260825) that
offset sits inside the SceneGraphManager per-frame tick's camera-copy block,
which produced a plausible story ("we activate camera slot 0, the tick copies
into destroyed passes") and a planned fix that would have done nothing — the
cabinet runs 20260915, where the same offset is `MOV RDI,[RBX-0x20]` in the
manager SHUTDOWN: the engine freeing the destroy vector's storage through the
allocation header in front of it. Our mod-installed 256-entry buffer was a
bare `VirtualAlloc` block (page-aligned ⇒ `begin−0x20` unmapped).

**Rules:**

- A `module+0x…` crash offset is only meaningful against the file that was
  running. The maintainer's cabinet build is often NOT the Ghidra program —
  check `log.txt`'s `build timestamp of dll` / md5 against `~/Desktop/
  ddr_modules` and disassemble THAT image (capstone over the PE; the sweep
  table in the RE doc gives the per-build function starts). A story that
  "explains" the offset against the wrong build is worse than no story.
- Every buffer the engine's `me::` allocator hands out carries
  `{allocator* @-0x20, raw @-0x18, size @-0x10}` and every engine free walks
  that header (`FUN_1801de6e0`: lock, free, `--refcount`, unlock, dtor at 0).
  Anything of OURS that an engine code path may free — a vector's storage we
  installed, a block we handed to an engine-owned pointer — must carry a fake
  header pointing at a mod-owned no-op allocator with a refcount that never
  reaches zero. "The engine never frees it" needs the destructor decompiled,
  not just the steady-state flush.
- Before a "deactivate X we activated" fix, confirm stock ever runs without X:
  camera slot 0 is ACTIVE in stock World (`FUN_180023f10` sets `+0x3F4 = 1`
  for slot 0), so the tick's copy block runs every stock frame.

## Scene callbacks fire BEFORE `createNextSequence`: the live child is the OLD sequence (2026-09-16)

`scene == GAMEPLAY ∧ live_dps().is_some()` looked like a DancePlaySequence
gate; for the first frames of scene 28 the TransitionSequence's active child
is still the stage-indicator sequence, and the SceneGraph enable bit is
still set from the previous song, so the Background Dancers showed their
scene at 33–43 ms into the window (before their own nodes were built) on
every song whose loader scenes took under a frame. `live_dps()` never checked
the child's TYPE. Rule: any "the DPS is at step N" predicate must verify the
vtable (`song_reset::dps_step()` via the RTTI `dance_play_sequence_vtable`);
a scene id plus a non-null child is not an identity. Corollary for per-node
"show" flags: clear them per OBJECT after that object's first valid publish,
never once per window on an edge — objects created after the edge miss it.

## `afp_patcher` byte gates can't tell legacy skins apart; texture tools disagree on image size (2026-09-25)

`afp_patcher` keys patches by exported name, and every DDR SELECTION legacy
package exports World's names (`dance_judge`, `01_fullcombo_single_normal`
…). The `dance_fullcombo000N` AFPs are byte-identical between skins 2 / 3 and
4 / 5, so "the bytes match a staged template" does not identify the IFS that
is streaming. A patch whose new shapes have no geo / afplist entry in that IFS
draws nothing. Rule: pick the staged entry by the song
(`ddr_selection::legacy_package` + `armed_skin()`), then byte-gate against it.
Separately: `ifstools` extracts textures at their **imgrect** size (the
padded slot, e.g. 346×63), while bemaniutils' `IFS(decode_textures=True)`
decodes at the **uvrect** (344×61). The donor-anchored atlas clone and the
per-image serving both place the PNG at the imgrect origin, so size legacy
art to the imgrect (World's older art is uvrect-sized, one pixel up-left,
invisible in practice). bemaniutils' `ifsutils` writes `texturelist.xml` as
binary kbin; read it with `kbinxml` (an ifstools dependency).

## `PlayerWork` +0x50..+0x6C is NOT build-invariant — the chart triple moved (2026-09-25)

The Multiplayer Bot's research table called `PlayerWork+0x50/+0x54/+0x5C` (style /
committed mcode / selected difficulty) "build-invariant" and the impersonation
hardcoded them. On 20250805 / 20260224 they are `+0x60/+0x64/+0x6C` (the game's
own TARGET lookup and the DPS loader's difficulty getter read those there), while
`+0x4` entered and `+0xC` name did NOT move — so a spot-check of the entered byte
and the name on an old build proves nothing about the fields further down. The
flip wrote three unrelated bot fields the restore never puts back. Rule: every
`PlayerWork` field past `+0x15` needs a derivation (`player_work_chart_offsets`,
decoded from `ghost_id_lookup`, is the one for the chart triple); cross-check a
"same on every build" claim with a function on the OLDEST build that reads the
field, not with a neighbouring field.

## The name plate is `char[9]` read inline everywhere; name glyph fonts have no parentheses (2026-09-25)

`PlayerWork+0xC` is 8 chars + NUL (`+0x18` is the next field) and ~10 routines
read it inline (plus one `getName`), so nothing longer can go there. Every name
display is a `sequence::SpriteLayer` of per-character bitmaps
(`cote_edge_*` in gameplay, `cote_shadow_*` on results, both in
`common_texture_v3`); the char→name map spells out `& , $ . ! - ? % + / ~` but
the atlas only ships A–Z, 0–9, `& $ ! - . ?` and `blank` — `(`, `)`, `[`, `]`
render as blanks. Extra text next to a plate = a second SpriteLayer on the same
parent clip + anchor (`multiplayer_bot::plate_label`).

## FilterButton visuals are lazy and on-screen-gated — scrolling BM2D layers can't reveal an unbuilt row (2026-09-27)

`FilterButton::CreateVisual` never runs inside the builder or factory. The generic
Component tick calls it (vtable slot 3) when `visible && on_screen` flips, and
`on_screen` tests the button's **layout** rect against the 1280×720 virtual screen
with a 20 % margin (top < 864). `series_filter_scroll` scrolls by offsetting BM2D
layer Y in `set_position`, leaving layout untouched, so a cell laid out below the
band never gets a movie no matter how far you scroll. It can also re-run with a new
layer id. Track buttons by `this` (registered from the builder), refresh the
layer id on every CreateVisual, and cap grid rows (series_expansion enhanced mode:
24 below the tab row).

## `CMP r64, imm8` sign-extends: a loop bound of 128+ with an unsigned `JBE` never ends (2026-09-27)

The jacket-thumbnail ARC loop is `INC RSI; CMP RSI,imm8; JBE`. Patching the imm8
to 0x80..0xFF compares against `0xFFFF…FF80+`, so the loop runs until the 4096-slot
resource pool is exhausted and then writes at negative indices — the real cause
of the old "bound 255 crashed AVS" report. Clamp any imm8 bound patched into a
`CMP r64` to 127 (series_expansion does, in both modes).


## The FPS target is a fullscreen refresh REQUEST, not a frame cap — windowed ignores it, sub-60 bricks fullscreen (2026-09-27)

`fps_target_imm32` ends up as `D3DPRESENT_PARAMETERS.FullScreen_RefreshRateInHz`
with `PresentationInterval = ONE`: the game renders at whatever vsync paces it at.
In windowed mode (spice2x `-w`, the CrossOver dev loop) both the game's gd layer and
spice2x force the rate to 0, so EVERY preset renders at the desktop refresh (120 on
a ProMotion Mac) — testing fps-unlock windowed proves nothing. In fullscreen a rate
the monitor doesn't enumerate (any 20/30) fails all three `CreateDevice` attempts →
no renderer, and the persisted selection can't be undone from the menu. Sub-60
targets therefore never touch the imm; `fps_unlock/limiter.rs` paces the loop and
raises the game's 2/59.94 s per-frame dt clamp (`docs/fps_frame_limiter.md`).

## A filter cell's layout box is not spacing — its movie is centred in it; force line breaks with a FilterHeader (2026-09-27)

`GridPanel` wraps only on overflow, so a narrow cell followed by a wide-enough gap keeps
the next item on the same row (MUSIC TITLE: Z 42 + OTHER 108 + ア 54 = 204 ≤ 216).
Widening a button's `+0xA0` size to eat the rest of the row does NOT work: the per-frame
update places the movie at `pos + size × 0.5`, so the visual slides to the middle of the
enlarged box. The real break is the stock `FilterHeader` (grid-wide, 1 px, not focusable).
Only the VERSION builder builds one, but its construction is a short fixed sequence
(`filter_header_alloc`: `operator new(0xF8)`, Component ctor, two vtables, field inits,
`children.push_back`, `+0x60` = grid) that a builder detour can replay —
`improved_song_title_sorting/hooks.rs::push_row_break`.

## A pack's decoded offsets may count the chunk header you stripped; node kinds can share a record and differ in the links (2026-09-30)

SuperNova's `.TZM` MODEL / MOTION offsets are relative to the chunk WITH its header
(0x30 / 8 bytes) in front of the decompressed data — every section landed 0x30
"inside" its first record until the header size was subtracted, which is what made
the 0xD0 node record look name-last and conjured a 23rd unnamed bone that overran the
file by 0x50. When a layout hypothesis leaves a record straddling EOF, shift the base,
don't invent a field. The same 0xD0 record serves objects and joints but its
`links[8]` differ: joints `{parent, first_child, next_sibling, prev_sibling, 0, 3,
0, 0}`, objects `{mesh_slot, 0x80000000, parent, first_child, next_sibling,
prev_sibling, 0, 0}` — reading the joint layout on objects gave a plausible-looking
chain (each object "parented" to the previous) that only the stages exposed. Verify
a hierarchy read against geometry (a rotated part must land where the art needs it),
not against whether the indices look sane. And a uniform `SCALE` node folded into the
unit scale must be dropped from the world composition too, or it applies twice
(`tzm_dump.unscaled_bones`): the check that catches it is a clip re-evaluation
against the source pose, which the port runs on every clip.

## An fcurve key's "zero" float is an int; a camera FOV is only a number until you know its axis (2026-09-30)

SuperNova's MOTION fcurve keys (`flag 3`, 7 floats) carry the interpolation TYPE in the
4th slot as a raw u32 (1 linear, 2 Bezier) — printed as a float it is `1.4e-45` and
rounds to 0, which made the whole slot look like padding. Any "always 0" float in a
record of otherwise sensible floats deserves a `view(uint32)` before it is declared
unused (`tzm_dump.fcurve_interpolation`). The binder that settled it was found by
searching the ELF for the track KIND constants (`li v0,0x516`), not the key layout.
Likewise the camera's kind-7 "FOV 0.936 rad" only became actionable once its axis was
pinned: 0.93616 = 53.638° = XSI's default (HORIZONTAL) camera FOV, and exactly the
horizontal angle of A3's stock Maya cameras (41.53° vertical at aspect 1.333) — two
independent tools agreeing on one number is the evidence, not the value itself. For a
16:9 port keep the VERTICAL extent; World's camanm recipe then yields a legitimately
NEGATIVE slot-2 degrees for game hFOVs past 90° (`atan2` handles it in the game, the
DLL and the add-on alike) — don't "fix" the sign.

## World's `.sanm` is alive in the DLL now; its tracks are packed but file-aligned (2026-09-30)

The engine never played `*_play_loop.sanm` (registry collision, format doc §8), but the
data in the stock arcs is real: `gm_boom00_bg` scrolls its sky, `gm_dawnstreet00_glo`
pulses its `_c` glow. The Background Dancers director now samples a part's `.sanm` on
the stage clock into the item's private material copies (`core::anm::sanm`, frame-board
material lane, `render_item::set_material_params_raw`), so those stock effects PLAY as
well as the SuperNova port's — a fidelity change to stock stages worth knowing when a
sky or glow "suddenly moves". Writer trap: the stock type-14 chunk pads its offset list
so every track's times / values sit 16-byte aligned in the FILE while the tracks
themselves are packed back to back; `anm_dump._layout_tracks`'s relative alignment only
matches when the first track starts aligned (`write_anm` pads the list for that).
Anything that reads material copies per frame must not `is_readable`-probe (a
VirtualQuery per part per frame); the resource header was probed at build.

## A sequel's "same" assets are not byte-identical, and "identical" is not "complete" (2026-10-03)

SuperNova 2's costume-01 skins looked like re-exports of SuperNova's (same sheets, same
rigs) yet every body had ~25 % more strip vertices and 10 % fewer unique triangles: the
re-export packed the strips better AND cut the eyes / mouth out of the body, moving them
to a per-skin `_face.TZM` mask the game hangs off the Head. A port that skipped the
"optional expression overlay" would have shipped sixteen faceless dancers — the body
textures still carried a painted face, so a texture-level check said "fine". Verify
geometry equivalence by the set of unique triangles (positions rounded, sorted triples),
not by vertex / triangle counts, and when a pack carries meshes you plan to drop,
render the body WITHOUT them first. Two more traps from the same packs: the rig root is
named after the pack (`afro01`, not `globalSRT`) while the clips keep the original
rig's root track, and CONCENT's root carries a pose offset its object chain cancels —
the game binds the clip root by position and discards that offset (with it the
character hovers 4 cm; `tzm_dump.clip_worlds` now does the same). And `gus02.TZM`
lists a stray 128² face sheet FIRST: never take "the pack's texture" by position when a
MATERIALLIST says which sheet a mesh uses. On the product side, two games' content
that is byte-identical (the 20 stage packs) belongs in one merged source folder — a
renamed source changes the option-row id (`background_stage_ddr_suprnva_1_2`), so a
persisted pick is orphaned once; say so in the hand-back.

## An accessory's own loop rides on every dance clip as an extra joint (2026-10-03)

SuperNova 2 spins CONCENT's chest fan from a 4 s record in the FACE pack (`fan01`, a
kind-2 Q T track), independent of whichever routine plays. World has one `.anm` per
routine and no second clip lane, so the port gives the fan a joint of its own under
`Spine1` (pose = the pack's object chain below its root, bind = the joint's bind × that
chain — the same place `part_overlay` puts the vertices) and resamples the loop onto
each clip's key frames, wrapping on the loop's period (`tzm_dump.attach_part_bone` /
`part_spin_track`). Two things made it exact rather than approximate: an object's T is
applied before its own R (`local = T · R`), so the composed joint's translation is the
chain's and only the orientation carries the spin; and a 30 fps dance clip keyed at odd
scene frames sits half a key off a 30 fps loop keyed at even ones — slerp the fractional
index, don't snap. The `.anm` evaluator then reproduces the record (3°/frame) with no
new runtime code.

## Content folder names must be legal on the Windows cabinet, not just on the Mac (2026-10-03)

A source or friendly folder under `data_mods/custom_models/` IS the menu label, so it is
tempting to spell game names verbatim. macOS accepts names that Windows cannot hold. A
trailing dot or space (the requested `DDR PARTY COLL.`) is silently stripped by Windows
extraction / scp, and Git for Windows (`core.protectNTFS`) refuses to check it out.
`< > : " / \ | ? *` are invalid outright, and Party Collection's own names carry `:` and `/`
(`KONSENTO:01(1st)`, `KONSENTO:03/2(4th)`). The tree then checks out fine on the Mac and breaks
only on the cabinet or a tester's PC. Spell labels from the allowed set (letters, digits,
space, `-`, `.` mid-name), ≤ 15 bytes, and check the whole tree before handing back:
`find data_mods/custom_models -name '*[. ]' -o -name '*[:<>|?*"\\]*'` must print nothing. The
slug (`sources::slug`) ignores punctuation, so renaming the folder for Windows keeps the same
option-row id.

## Hudson HSF key arrays are not sorted, and "codec 1" is not "stored" (2026-10-03)

Two traps from the Hottest Party (Wii) port, both silent:
- **HSF curve keys are unsorted.** MayaConverter writes pre-roll keys at NEGATIVE times right
  after key 0. One stg23 UV track has key times `0, -84, 12, 112, …`. The game scans: the first
  key with `t < time` for step / linear, and the first segment `k[i-1] <= t < k[i]` for Hermite.
  A `searchsorted` evaluator returns plausible but wrong values, with no error. Use
  `hsf_dump.sample_curve`, which mirrors `hsfmotion.c`. The dance clips happen to be sorted,
  so a clip-only check does not catch this.
- **HuData codec 1 is Hudson LZ.** It is not raw bytes, even though the header looks like a
  stored entry (`{size, 1}` + data). Check it: the entry's span is smaller than `size`
  (0x2476 bytes for 0x8080).
- **Read a pack whole before you sanity-check its offsets.** `is_pack` on the first 64 KiB
  rejected every pack whose last offset lies beyond that, and 185 of 197 packs were skipped
  without a word.
- **A white-textured stage is not broken.** Its colour comes from the vertex colours
  (vtxMode 5), which the `_vc` shader multiplies in. Workbench's TEXTURE mode ignores them, so
  render the preview with a texture × COLOR0 emission material before you judge it.

## Blender's `color` accessor re-encodes vertex colours; a PSX flat colour is not 0x80-scaled (2026-10-04)

Two colour traps, both silent, both found on shipped content:
- **Write COLOR0 with `color_srgb`, never `color`.** A BYTE_COLOR attribute stores sRGB-encoded
  bytes and the add-on exporter writes those stored bytes (`color_srgb`) as the D3DCOLOR.
  `foreach_set('color', …)` takes LINEAR values and encodes them: a source 0.5 ships as 188,
  0.2 as 124. Every stage port and the SuperNova/X dancer port did this, so 726k stage vertices
  shipped too bright and desaturated. White and black are fixed points, so an all-white
  dancer looks fine and hides the bug. Alpha is stored linearly (probe-verified, Blender 5.2.1).
  Check a port by comparing the exported bytes with the source bytes, not by eye. Every affected
  source was re-ported. `scripts/fix_vertex_colour_srgb.py` undoes the encoding in place (±1 byte)
  for a model from an older checkout, and refuses to write without `--legacy-port`: running it on
  a correct port darkens it a second time.
- **The 573 dancers' untextured polygons are drawn at face value.** They are libgs TMD lit
  primitives: the GTE lights the RGB and the GPU draws it as is (`0xFF` = 1.0). Only a TEXTURED
  primitive modulates with `0x80` = 1.0. The ports doubled the flat colours and clamped at 255,
  which is how FESTIVAL's Rage 1 got salmon hair beside a brown-haired face texture.
  The tell: ~40 % of the doubled swatch channels sat at 255. When a "0x80 = 1.0" rule clamps
  that often, the rule is wrong.

## `port_lib.conform` assumed a T-pose, metre-scaled source (2026-10-04)

The Ironmouse port, a UE5 Fortnite rip, broke three silent assumptions:
- **Terminal bones keep their REST orientation.** `conform` reads every direction from rest
  data, and a bone with no `next_of` gets an identity rotation. On an A-pose source the forearm
  swings ~45° up to the T-pose while the hand stays as it was, bent 45° down at the wrist. Pass
  `follow_parent_rot=(hands, toes)`. The older Peter script did not hit this because it read the
  current POSED matrix instead of the rest one.
- **`terminal_len` is wrong on a centimetre FBX.** The FBX imports with armature object scale
  0.01, and `L / pb.bone.length` divides world metres by armature-space centimetres, which makes
  the stretch 100× too large. Leave `terminal_len` out and let `s` keep the size.
- **The stretch axis is the bone's Y, and on a UE rig Y runs across the limb.** `conform` printed
  "Y axis is 90 deg off its child" and would have thickened the limbs instead of lengthening them.
  Blender's automatic bone orientation fixes most bones but aims thigh / `spine_04` at a helper
  child. `align_chain_bones(fa, next_of)` re-aims the chain in edit mode. Always read the
  conform WARN lines. A clean preview does not show this when the stretch factors happen to be
  near 1.

## A persistence mode that exists for one topology is a hole in every other (2026-10-08)

`PersistMode::SaveOnly` (WebUI cosmetics, VIDEO SIZE, weight/calorie) was designed around a
server that honours the injected `mod_*` fields: send on save, let the game's own `<customize>`
load bring it back, mirror game → menu at SONG_SELECT. The JSON cache was deliberately skipped
to keep that load path the single source of truth. But the JSON leg exists *precisely* for
servers that don't honour the injected fields — and a user running `persist_network=false`
had NO persistence path at all for those rows: nothing emitted, nothing cached, and the
scene-25 mirror faithfully re-copied the server's defaults into the menu every card-in.
The log looked healthy (`save — wrote 23 option(s)`), it just never wrote the 9 that mattered.

- When a mode opts a row OUT of a persistence leg "because another channel covers it", check
  what happens when the operator turns that other channel off. The gates are independent
  config keys; every cell of the (mode × gate) matrix must persist somewhere or be documented
  as intentionally volatile.
- Fix shape: the framework raises `custom_options::save_only_json_fallback()` when
  `persist_network=false && persist_json=true`; `SaveOnly` rows then join the JSON cache in
  both directions, and the owner's scene-25 sync flips from mirror (game → menu) to drive
  (menu → game) for rows the cache or player chose (`value_is_authoritative`). Untouched rows
  keep mirroring so a server/web-UI value isn't clobbered by a stale default on first boot.
- A `SaveOnly` row with a non-identity wire mapping needs BOTH persist transforms now; a
  `save_transform` alone leaves the JSON prime writing raw wire values into the registry.
- Side lesson: the one-shot `option_menu_settings` "no registered option" WARN was computed
  against a menu's filtered snapshot, so the first mod-menu open listed every in-game-only row
  as a typo — a decoy that pointed exactly at the rows under investigation. Compute "unknown"
  against the full registry, never a view.

## "Hold the last music count" freezes every animation driven by it (2026-10-08)

- Background Dancers' scene time is a pure function of the music count. `song_reset::
  first_anchored_frame()` reads false from DPS step 8 (song-end tail) while the music is still
  playing, and the clock "held the last count" there — intended as "A3 keeps dancing through
  the tail", it actually posed every dancer/camera at one instant: testers saw the dancers stop
  just before the song ended.
- Fix: `clock.rs` extrapolates the last anchored count on wall time at the count/wall slope
  measured since the latch / last rewind (so song-rate mods stay in step; < 1 s baseline or an
  out-of-range slope ⇒ 1:1). Any consumer that "holds" a clock across an anchor loss should ask
  whether it means "frozen" or "still running".

## A "latest result" cell keyed by parse completion is not "the current selection" (2026-10-09)

- `chart_length::latest()` was written only when the worker FINISHED a parse. Cache hits never
  touched it, so scrolling back to an already-parsed song left `latest` on whatever song was
  last parsed cold. Training Mode's highlight seeder keys off `latest`, so a revisited song kept
  the previous song's SONG END TIME max while the wheel (which reads the per-code cache) showed
  the right length. Testers blamed London EVOLVED because its three A/B/C entries sit adjacent on
  the wheel — the natural place to bounce back and forth between already-parsed songs.
- Fix: `latest` tracks the most recently REQUESTED code; a cache hit republishes immediately and
  a parse landing for a superseded code is dropped. Any "most recent X" cell consumed by a
  second module must be updated on every consumer-visible event (request), not only on the
  producer's expensive path (parse) — and the fallback gate that used to read `latest().is_none()`
  as "service not driven" needs an explicit `is_driven()`.

## Joint-local meshes may live in ROTATED joint frames; a translation-only bind twists them (2026-10-10)

The DDR for Windows (2002) port looked right in the clip check (joint positions within 0.1 mm)
and wrong on screen: every arm and leg segment pointed the way it was modelled, not the way the
joint sat. The 573 bakes its meshes in untransformed joint space, so its port could use
identity-rotation binds at the rest offsets. The PC bake pre-rotated each joint's vertices into
the joint's `GsCOORDINATE2` frame, so the mesh only reads correctly under that joint's full rest
MATRIX. Rule: when a format stores one mesh per joint plus per-frame joint matrices, the bind is
the rest-pose MATRIX of that joint (`rest_matrices`), never just its translation — and a joint
error metric cannot catch this, because the joints are in the right place either way. Look at
the rest render before trusting the numbers; a limb sticking out sideways is this bug.

Two smaller traps from the same port: a background Blender batch started from a tool shell dies
when that shell call is reaped (run it under `nohup … &` and poll the log), and `.data` pointers
can land in `.bss` — they read 0 at run time, and the raw file bytes there are garbage, so a PE
reader for compiled-in game data must return zeros past a section's raw size.

## The outline hull z-fights any skydome it is allowed to twin, and only in gameplay (2026-10-10)

SuperNova stage020's sky dissolved into black hatched blocks during play but previewed clean in
the options box. Not a texture or format problem (the DDS and `.model` were fine); it was the
DSU inverted-hull outline. The port script's `SKY_NAMES` heuristic had left the sphere in the
`dec` layer, so `restyle_allowed` (which exempts only `*_bg`) gave it a black hull twin. From
inside the sphere every fragment reads as back-facing, so the whole sky got a shell pushed
`0.00308 + 0.000375 · depth` m behind it — 0.24 m at 631 m, which is exactly the 24-bit depth
quantum there (`z² / (0.1 · 2²⁴)`). Preview never builds hulls (`HullPlan::none()`), hence the
"only in gameplay" split; the other SN skies are `bg:-2` and were name-exempt by luck.
Two fixes: the data (part renamed to `bg:-2` like its siblings) and a geometric safety net —
`instance_plan::HULL_MAX_EXTENT_M` (150 m, from `ktmdl::bbox_extent`) skips the hull for any
stage part that reaches that far, whatever its layer name; the push is sub-pixel past ~200 m
anyway. Rules: a visual bug that is gameplay-only but preview-clean is one of the gameplay-only
layers (hulls, stock pass sort modes, the real camera set, dancers) — diff that table first
(`.agents/summary` / this file) before suspecting the asset; and never gate a geometric
mechanism on a naming convention alone when the geometry is available to check.

## "Can not find" for EVERY injected texture means LayeredFS isn't reaching the game — and one loader can't survive that (2026-10-18)

A Windows tester crashed at `gamemdx+0x1ac452` (`bm2d::data::Manager::Update`, null write at
`+0x308`) whenever a BACKGROUND customize row got focus; the maintainer's identical 20260915
install never did. The crash itself was the documented class (`docs/bm2d_background_preview_research.md`):
Update treats a *failed* FileManager load as finished and dereferences the inner-IFS object
that was never registered. What was new was the diagnosis path: the same logs were full of
`afpu-render: get_bitmap_info[seop_item_*] can not find` — the Mods tab title, every option
label, preview images, S-Marvelous and song-length textures — i.e. **nothing LayeredFS
generates at runtime was being served**, while `avs_fs_lstat` of the alias arcs still
succeeded (the registry entries had a valid arc index). On a healthy install there are zero
`seop_item` misses, so any miss is a serving failure, not a label bug. Nothing in our log said
so, because the redirected `avs_fs_open` failing inside AVS was silent; the tester's 55-char
install root (`C:\Games\<long name>\contents`) put every served path at 127–140 chars, right
across libavs's 128-byte `GetLongPathNameA` buffer in its native open (`FUN_1800082c0`, which
also `strcmp`s the input against the long form — case-sensitive).

Rules: (1) when a report shows "can not find" for assets that are atlas-cloned or cache-served,
stop debugging the asset and check the serving layer first — the tester's actual complaint
("I don't see Peter or CJ") was unlabeled rows, not missing dancers. (2) Any game loader we
feed generated names into must be proven loadable *through the game's own open* before the
request (`avs_layeredfs::read_mod_file_as_game`), because Konami loaders assume their own data
and have no failure path. (3) A redirected open that AVS refuses must WARN with the native path
and its length — install path length and casing are real-world variables CrossOver never
exercises. (4) The `GetLongPathNameA` fallback must match the mod folder as a path component,
not as the literal `.\data_mods` prefix: absolute paths are the ones that overrun the buffer.

## Gating death is not the same as preventing it — `GamePlayActor+0x2B7` is the matching-battle flag (2026-10-20)

The training loop's "death bypass" set `GamePlayActor+0x2B7` mid-song: it does block both
fail-out paths (`0x103C` → STEP_GAME_OVER and the DPS finish-poll), but it is really the
**matching-battle** ctor flag. In stock play it is set at construction, where it is also passed
into every GaugeActor as the gauge's own floor flag (`+0xD8`): the shared delta apply then clamps
the value at 1 and sends `0x103B` instead of zeroing it and sending the `0x103A` death. Set only
on the actor, the gauge still dies, `m_isDead` latches, and the run continues in a gate-up + dead
combination stock never produces. The old loop revived on the same frame, so nobody saw it; once
the revive was removed, holding that state for a few seconds (around the point stock would have
failed the player on sustained misses) hard-crashed 20260915 with nothing in
`ddr_hook_crash.log` or spice2x's dialog. The cause was never pinned down (the engine paths I
read look benign), so the fix avoids the state entirely: `song_reset::hold_gauges` raises the
gauge floor per frame (LifeGaugeActor has no floor, so its dead latch `+0xB0` is set at 1 life to
hold the last life).

Rules: (1) to make a run unfailable, keep the gauge out of the death state; never let `m_isDead`
latch and keep playing. (2) When a fix removes a same-frame cleanup ("revive immediately"), the
state it used to clear becomes long-lived and untested — check whether stock ever holds it.
(3) A hard crash with no SEH log and no spice2x dialog is a fail-fast / process exit class —
don't expect the crash log to explain it.

## StepMania pack loader traps (2026-10-24)

**An LZ77-compressed PNG arc member renders as a flat coloured square.** The first injected
jacket (`data/jacket/<b>_jk.png` packed by `arc_tool.py pack`, which compresses by default)
drew purple on the stage panel and red on results — no error, no crash, just
`afp_mc_load_bitmap no <b>_jk`. All 266 sampled stock PNG jackets are stored raw; DDS
thumbnail members may be compressed. `core/arc.rs` writes uncompressed, so the DLL path is
safe; any offline packer must store PNG members raw.

**The guideline (beat-line) drawer loops on `get_offset_y` until the offset passes 720 px.**
It is the only `get_offset_y` caller bounded by distance rather than by note count. A
display remap that returns 0 (StepMania `#SPEEDS` to 0) or a decreasing offset (negative
`#SCROLLS`) hangs the whole game thread (cabinet run #9: dancers frozen, test menu dead,
keepalive still logging). `scroll_remap` therefore routes that call site to the trampoline
(stock math) and refuses to publish any table if the bypass did not land; the speed
multiplier is floored at 1/64 as a second guard. Rule: before remapping a position function,
find every caller that iterates "until position > bound" and keep it on stock values.

**Warm boots trust cached artefacts AND cached rejections.** Changing a conversion parameter
(duration cap, lead-in rule, title choice) silently does nothing for songs already indexed:
"Cheper" stayed rejected after the 60-min cap landed. Bump
`services/stepmania/model.rs::FORMAT_VERSION` with every change to conversion output or
`index.bin`; the cost is one re-index (~25 ms/song).

**The DLL never indexes StepMania packs; `ddr_world_hook_prep.exe` (`prep/`) does, before the
game.** (2026-10-25, after a 14,000-song library stalled a tester's boot for 15 minutes with a
clean log.) Cache ownership is the race-freedom argument and is strict: the tool writes
`index.bin`, `ssq/`, `xsb/`, `tn/`, `sync.bin`; the DLL writes `xwb/`, `jacket/`, `lru.bin`,
`thumbnail/`. Never add a DLL write to a tool-owned file (the old `mark_audio_failed` was the
one such write — it is session-only now) and never add a tool write to a DLL-owned one. The
DLL loads `index.bin` at step 0', validates records read-only on a thread (`validation.rs`;
the `startup.arc` fingerprint waits ≤ 15 s) and drops anything whose artefacts or source
stamps changed. There is no in-game timeout/partial-injection path any more; a boot without a
tool-written `index.bin` injects nothing and WARNs once.

**The tool must BE the DLL's pipeline, mounted — never a re-implementation.** The warm path
trusts a record only when fingerprint + identity + artefacts match, so a tool that converted
even slightly differently would produce a cache the game re-validates and the next tool run
re-converts. `prep/` mounts `src/core/*` and `src/services/stepmania/{cache,ceiling,convert,
identity,model,musicdb,records,sync_state}.rs` by `#[path]` with `log_*` macro shims at its
crate root; the former `tools/sm_pack_check` (which had its own `convert_song`) is gone,
folded in as `--dry-run`. Mounted files may import only `crate::core::*`, siblings via
`super::`, and `crate::{log_info,log_warn,log_debug}`. One asterisk on "byte-for-byte": BC1
thumbnails (`tn/*.dds`, texpresso) differ by one block endpoint ±1 LSB between an ARM host
and the x86 DLL — float rounding, invisible, irrelevant to the warm path (fingerprints cover
sources). On a Windows cabinet both sides are x86.

**Injection has a ceiling (`ceiling.rs`), never a knob.** `MAX_INJECTED_SONGS` (30,000 —
just under the gs texture table's hard 30,208; tested to 14,138 on 2026-10-26), first by
`pack/folder` name, and NOTHING under a stock-sized XML arena. The arena is the AVS
property-tree arena (`song_limit_expansion`, now 64 MiB, defined once in `ceiling.rs`), not a
text buffer; the stock 716 KB document fits 1 MiB, so text ≤ arena × 2/3 is the budget the
transform enforces as a last net. Raise the constant by testing, never per cabinet; the tool
prints what the game will inject so the operator trims packs instead.

**Injected songs are the LAST boot work items.** Their mcodes (9,000,000+) and their
position in `musicdb.xml` (appended) put them at the end of `CheckStepDataActor`'s work list,
so the fast-bootup invariant "the final item is always Stock" lands exactly on an injected
song. Anything that wants to keep the game's own analysis away from an injected file must
handle the final item specially (fast_bootup: entry vptr on a vtable copy whose `hasChart`
answers "no"; record flipped so the bad file never loads). Also, the boot's groove-radar
maxima are dead data on 20260721 (reset to constants at scene 7 and every new game), so
"an extreme custom chart shrinks stock radars" does not happen there.

**Early DLL log lines never reach spice2x's `log.txt`.** Anything logged before the
debughook attaches (LayeredFS install, index spawn, a fast cabinet's `startup.arc`
transform) is invisible on the cabinet; prove early-boot behaviour with a later summary line
or a marker file, not with an early INFO.

**Never hand the game's FileManager a load from the init thread.** `Application::onBoot`
drains the step-data manager with a blocking loop (`FUN_1801fe040`) right after it registers
`startup.arc`, and that loop pumps EVERY pending record until the queue is empty — including
anything the DLL's init thread registers meanwhile. A `.png` goes to the PngFileCallback, which
creates a D3D texture under the renderer's device mutex; before the device exists the mutex
handle is NULL and `FUN_1802392e0` spins on `WaitForSingleObject(NULL, 10)` forever, on the game
thread, with no window and no crash (deploy #7 of the prep-tool work, 2026-10-26: 236 % CPU,
`note_types_mine00_{s,m,l}.png` at records 1–3). The DLL's own `startup.arc` work (a 4 s
thumbnail-arc fallback build) is what widened the race so that `enable()` landed inside the
drain. Rule: `FileManager::Load` (and anything else that needs the device) is issued from the
frame pump (`widget_renderer::run_on_render_thread`) or a scene callback, never from
`init`/`enable`; `asset_loader` and `scene3d::arc_set` already follow it, `note_types_expansion`
now does too. Diagnosing a silent boot hang on the CrossOver install: don't kill it — `CX_BOTTLE=
bemani .../CrossOver/bin/wine winedbg --command "bt all" <wine pid>` (`--command "info proc"`
lists pids) gives every thread's stack as `module+offset`, and `--command "print /x *(unsigned
long long*)<addr>"` reads memory (gamemdx base = any `gamemdx (+off)` frame address minus the
offset; `DAT_1806f2f48` = the step-data manager, records at `mgr+8`, names at `mgr+0x28`).

**Step-data record status 5 is "loaded, no file-type callback", not "failed".** Live read of
onBoot's records (20260915): `.rlist`/`.csv`/`.xml`/`.db` files sit at status 5 with their
buffer and `+0x1c` = byte count; records a callback consumed (`startup.arc` → Archive,
`.png` → Png) are status 4. `docs/ultrafast_boot_research.md` §3.2 is corrected; SSQs (no
callback accepts `.ssq`) are the status-5 case, which is why onUpdate's status gate admits 5.

**A 14,000-song library hits SIX fixed limits, one per boot, and five of them are silent
(2026-10-26, deploys #6–#8i).** In the order they bite: (1) AVS property node cap — a tree
created without `PROPERTY_MODE_EXTEND` refuses the 65,536th node (`W:prop: read error by
mem[…](80092143)`), `createList` gets NULL and the music DB is EMPTY; the stock document is
~16,200 nodes and each injected entry 12, so it binds near 3,800 songs. (2) Step-data record
pool, 4,096 records, no overflow guard. (3) Arc loader chunk — `ArchiveFileCallback` parses the
cue + name tables out of the FIRST 512 KiB chunk with no bounds check; ~10,500 thumbnail members
overflow it and the name copy at `gamemdx+0x343D` faults. (4) GS texture table — 4,096 slots
(`Renderer::initGs` config `0x1000`, also the TextureData pool), one per resident wheel
thumbnail; when full, texture creation returns handle 0 and `FUN_18022f220 → FUN_180237630(0)`
faults on the I/O worker. The handle packs the slot in 15 bits, so 32,768 is the format's
ceiling — the texture table is THE ceiling on injected songs (30,208 after a 2,560 reserve).
(5) LayeredFS's own `_cache` index walk: 42k StepMania cache files made it lose the
`startup.arc` race (`CACHE_INDEX_SKIP`). (6) The 1 MiB XML arena (known). All patched from
`song_limit_expansion` (`ea3_boot` for anything `onBoot`/`initGs` constructs; the arena and
property-mode at the `startup.arc` open / `early_apply`), and `ceiling.rs` models every one of
them from the LIVE patch state so a late patch degrades to fewer songs, never a crash.
`scripts/aob_check.py --build … --pattern …` is the quick uniqueness sweep for a new AOB.

**fast-bootup's cache is only as fast as its verifier, and a stat per cached file does not
scale (2026-10-26).** At 14k songs the identity sweep (two `std::fs::metadata` per file,
single-threaded, ~3–10 ms each under Wine) published 100 s after the boot pass had begun, so a
fully-captured cache replayed nothing and every boot was the 2.5-minute first boot. Injected
StepMania SSQs are now identified by their index record's source fingerprint
(`cache::Identity::Indexed`, no I/O — the prep tool is the sole writer and re-converts exactly
when that fingerprint changes), the stock files are stat'd on 4 workers, and a verifier that
still publishes mid-pass amends the plan for the files ahead of the cursor (`late_replan`).
Result: `replay plan -- 78109/78110`, pass 134 ms, title at +24 s. Rule: anything that gates
replay must be O(1) per injected song or come from data the tool already wrote; never a stat
storm racing the game thread.

**Diagnosing a boot crash on the CrossOver install.** spice2x's stackwalker only prints when no
debugger is attached and only for the SECOND-chance fault; libavs's thread-task handler
(`thread-task.c:48`) swallows a hardware fault in an AVS-thread task and re-raises it as a C++
throw with no trace of the original site (the visible fault is then `kernelbase+0xD8B7`,
`RaiseException`, with a bogus record). `crash_handler.rs` now installs a first-chance vectored
handler that logs the first 8 interesting exceptions (C++ throws + hardware faults) with a
`RtlCaptureStackBackTrace` as `module+offset`, and the top-level filter appends the same
backtrace — read `ddr_hook_crash.log`, the first `first-chance ACCESS_VIOLATION … at
gamemdx.dll+0x…` line is the real site; map `gamemdx+off` in Ghidra (20260915 base
0x180000000). winedbg (`CX_BOTTLE=bemani …/bin/wine winedbg --command "bt all" <pid>`) is for
hangs; its `break <symbol>` did not work against this process. `scripts/game_nav/launch.sh`
must pass `-z`, not `-k`: with `-k` the DLL arrives moments before `ea3_boot` and LayeredFS
misses `startup.arc` (stock DB + `FastBootup: … LayeredFS never saw the startup.arc open`).

## A skinned normal carries the bone's scale — Big Head tripled the outline push on every head (2026-10-25)

The DSU outline hull pushes each vertex along its SKINNED normal by a world-metre amount
(`mdl_cel.hlsl::outline_out`). `skin_apply` multiplies the normal by the bone's 3×3, and Big Head
scales `bones[Head]` by 3, so every Head-weighted vertex was pushed 3× further: 9–20 mm of ink on
a 3× head, eye sockets filled black (the first dancers with eyeball geometry — the JoJo EoH port —
showed "no irises" and "distorted faces" only under BIG HEAD). Stock dancers hid it because their
eyes are painted on the face sheet. Fix: `normalize(ns)` before the push (DSU's own normals were
unit on its unit-scale rigs, so this is faithful); the two `mdl_*_outline.vs` blobs were rebuilt.
Rule: anything that converts a skinned normal into a world LENGTH must normalise it first — bone
matrices are not pure rotations once Big Head (or any per-bone scale track) is in play.

## A donor-rig dancer CAN carry extra bones: dynamic chains are appended after the 33 (2026-10-25)

Stock clips address bones 0..32 by index and `evaluate_into` seeds every untracked bone at its
rest local, so bones APPENDED after the 33 ride their parent at rest and the dynbones solver
(`dynbones_logic.rs`, resolved by `.b2it` name, `parents[i] == parent`) drives them like the Winx
hair. Requirements seen while adding Jotaro's chain / Dio's muffler: the game-space bind +x must
run along the segment (`edit_bone.matrix` with X = direction; the add-on exports the bone frame
as is), `ddr_bone_order` must list the new bones after the 33, the chain must be posed into its
REST (hanging) shape before the bake since that pose is what the solver returns to, and
`port_lib.export_and_check` now accepts ≥ 33 bones (palette ≤ 52, frame board 64 — a few chains
fit). `exclude=` lists the colliders a bone IGNORES (the anchored root link sits inside the torso
box). The dancer's whole-body clips still warn "33 bones, armature has 37" in Blender previews;
that is expected.

## A flat stage rig's `root` must be the GAME identity, not Blender's (2026-10-25)

The ASBR stage port's first animated parts looked right in Blender and wrong on re-import: every
mesh weighted to `root` (the whole static part) stood 90° on its side. The port had left the
`root` edit bone at Blender's identity; the exporter converts bone frames Blender → game
(`convert.rowmat_from_blender`), so that bind became a 90°-about-X frame, while the loop's root
keys are the game identity — the evaluator re-posed the root by the difference. Build root as
`eb.matrix = convert.rowmat_to_blender(identity)` (SuperNova's `build_part` does, via its game-col
binds) and read the exported bind back (`port_stage_asbr.export_part` asserts it). Related, from
the same port: a q48 (`0x1C`) identity decodes 2e-5 off, 1 cm at a 250 m cloud ring — key a
static root with an exact kind-1 float quaternion; and a decimated rotation track must not span
≥ ~140°: slerp takes the short way round, so a full-turn sky ring reduced to two keys spins back.

## nuccChunkAnm addresses its targets through the chunk REFERENCE table (2026-10-25)

Every other NUCC chunk stores page-relative chunk indices; an Anm's clump / bone / model indices
are into the page's slice of the (name, chunk map) reference pairs the chunk table keeps between
the maps and the index list (`nuccChunkPage.reference_size`). Read through the chunk indices they
"resolve" to plausible but wrong chunks (Page / Anm chunks as bones). The reference NAME is the
instance, the map the template, so one coord can be animated as many differently named
instances. `xfbin_dump` exposes them as `Page.refs` / `ChunkRef`.

## A camera set without `_non` shots films straight through every dance-clip switch (2026-10-26)

The director (`schedule.rs`, A3's CameraActor rule) hides each dance cut with a camera cut: at
the cut it switches to the next `_non` shot and holds it 1–2 s. With an empty `_non` list the
main shot just keeps running, so the dancer visibly snaps between clips on camera. Griffin House's
hand-authored set (`_st01..04` only) and the two ASBR stages borrowing it all did this. Any custom
camera set needs `_non` cut-aways; `scripts/gen_cutaway_shots.py` derives safe ones from the main
shots. (Rocky Mountain Village's black tree boxes from the same round were first blamed on the
skinned shader; the real cause was the DXT1 mip encoder — see the next entry.)

## A DXT1 re-encoder must keep the punch-through mode, or every mip of a cut-out turns black (2026-10-26)

`xfbin_dump.dxt_halve` (the block-space downsampler that builds the missing mip chains of the
ASBR sheets) always wrote DXT1 blocks with c0 > c1 — the opaque 4-colour mode — so the levels it
generated had no transparent texels. Level 0 came straight from the source, so close-up previews
were perfect; in-game the distant backdrop trees sample the small levels and drew as black boxes
(and "fixing" the shader changed nothing). Rule: a DXT1 block with any transparent texel must be
written c0 <= c1 with index 3 for those texels; and when cut-outs go black only at a distance,
check the mip levels before the material.

## Optional content packs: traps met while building them (2026-11-12)

- **Info-ZIP stores `.arc` uncompressed below `-9`.** The suffix is on `zip`'s built-in
  "already compressed" list (it means the 1980s ARC format), so `zip -r` wrote every
  pre-packed model arc as `Stored`: the base release zip was 119 MB instead of 30 MB.
  `-9` compresses regardless of suffix (`scripts/build_release_archive.sh`). Python's
  `zipfile` has no such list (`scripts/build_packs.py`).
- **A `match` on `mutex.lock().unwrap()…` holds the guard through every arm.** Locking the
  same mutex again inside an arm deadlocks the thread. This hung the test HTTP server in
  `updater/tests/packs_e2e.rs`; take the value in a `let` (or a block) first.
- **A child's stdin pipe is not closed "when the arm ends".** In
  `match x { A => { pipe.write_all(..); None } B => Some(pipe) }` the pipe is moved only in
  arm B; in arm A it lives until the function returns, so the child never sees end of
  input. `drop(pipe)` explicitly. `packs_e2e.rs` now also kills any updater run that
  outlasts 60 s (`wait_bounded`), so a harness mistake fails instead of hanging the suite.
- **serde deserializes a struct from a JSON ARRAY too** (fields in order). A file documented
  as an object must be checked for `is_object()` first — `[1]` parsed as a valid pack
  selection. `updater/src/packs/state.rs::from_object`, and the same check per pack entry
  in `catalog.rs`.
- **`git ls-files -s` blob ids make a lossless-move check cheap**: compare them with
  `git hash-object --no-filters --stdin-paths` over the copy. Used to move 31 536 model
  files to the assets repository.
- **macOS and Windows file systems fold case**: a test that creates `Custom/` and `CUSTOM/`
  as two folders gets one. Compare by slug instead of creating both.

## A chart over 8,192 notes cannot be saved — the attempt kills the game before any save hook runs (2026-11-12)

A stage record's ghost stream (`rec+0xB8`) has one byte per note of the CHART, allocated up
front, and the save format gives it 8,192 characters. `ReflectSavePlayerData` copies all of it
into a `0x2004`-byte staging field with no bound, and arkmdxbio2 then `strcpy_s(…, 0x2001, …)`s
it into its job: `0xC0000417` in arkmdxbio2 from `SavePlayerDataActor::onUpdate`, at the end of
the song. Both copies are UPSTREAM of the ess `save_sender` detour, so "the save is suppressed"
protects nothing here — suppression only stops the send. Rules: a policy that must stop a save
from being *built* belongs on the request (`stage_save_request`; an idle save state reads as
"finished, success" to the actor's poll), not on the sender; and when a custom chart crashes
only at song end, suspect a per-note stream meeting a fixed-size save field before the results
screen. `scripts/gen_stepmania_marathon_test.py` makes the repro (20,000 steps in three
minutes). RE: `docs/stepmania_runtime_packs_feasibility.md` §20.

## `avs_fs_lstat` returns 1 / 0, not 0 / -1 — and 20261027+ probes split SSQs with it (2026-12-02)

libavs-win64's `avs_fs_lstat` (ordinal 100; `XCnbrep7000063` in the copy disassembled)
returns `1` when the path exists and `0` otherwise (NULL args included); every gamemdx
caller tests `AL != 0`. It
never returns a negative value, so a `rc < 0` failure test reads every missing file as
present with a zeroed stat (`avs_layeredfs::file_hooks::avs_stat` has exactly that test —
its only consumer, the arc cache hash, then hashes `path:0:0` instead of `path`; harmless
but wrong). This matters more since the 20261027 update: the SSQ path builder lost its
song table and now calls `avs_fs_lstat` on `data/mdb_apx/ssq/<b>_1..5.ssq` for every new
basename (latched per process), so our lstat hook's answer IS the game's split-file
discovery. RE: `docs/split_ssq_research.md` §11.

## Scene ids are build-numbered — the crate speaks canonical ids (2026-12-02)

`createNextSequence`'s switch is renumbered whenever Konami adds or removes a scene:
20260721 inserted canonical 39 (20250805 / 20260224 have 58 cases), and 20261124 removed all
three `SelectMusicTerminateSequence` cases (26, 48, 50), so its GAMEPLAY is raw 27 and every
`scene::GAMEPLAY` gate (S-Marvelous, quick restart/fail, …) silently went dead on the first
20261124 boot — nothing failed to resolve, the mods just never saw scene 28. Rules: compare
only against `types::scenes::scene` constants (canonical = the 20260721–20261027 numbering;
`scene_manager` translates via the derived `core::scene_layout`), pass `finish` the id from
`scene_manager::game_scene_id_1idx`, and never assume scene 26 exists — 20261124 goes
SONG_SELECT → STAGE_INDICATOR directly (`scene::is_stage_entry`). A boot log whose scene
lines show `UNKNOWN_n` / `BUILD_ONLY_RAW_n` around a play cycle, or a song played entirely
inside a non-GAMEPLAY scene, means the layout moved again — check the
`[+] scene_layout (derived)` line. RE: `docs/ddr_world_scene_ids.md`.

## RTTI: the first CompleteObjectLocator of a UI class is a secondary base (2026-12-14)

Every multiply-inherited `sequence::` UI class (Component, GridPanel, View, MusicCard,
OptionTab, …) lists its secondary-base COLs (`offset 0x28` ISelectable, `0xc0`, `0xc8`)
BEFORE the primary one in `.rdata` on every supported build, so "first COL whose
TypeDescriptor matches" yields a sub-vtable with 2 meaningful slots. `find_vtable_by_rtti`
now picks the COL whose offset (COL+0x04) is 0; when you need a secondary vtable on purpose,
add an explicit offset parameter rather than relying on table order. Related traps met in
the same step: the ALL MUSIC wheel holds every song (≈1500 here) as GridPanel children, so a
Component walk must skip off-screen slots cheaply or any node budget is spent before the
visible cards; and `overlay_draw` untextured quad colours render as `0xAABBGGRR` (a
"cyan" `0xE000E0FF` drew yellow). RE: `docs/touchscreen_native_research.md` §11.2.

## Song wheel: a selection scrolls the wheel before the next tap lands (2026-12-14)

`find_nearest_valid` on the song wheel moves the cursor at once, and `GridPanel::onUpdate`
eases the new current card to its fixed row (top at y 280) within a few frames — so after a
tap selects a card in another row, the card under the finger is a *different* one 100 ms
later. Any "same item twice" logic on the wheel (double-tap = select + decide, R44) must
remember the first tap's rectangle and treat a tap inside it as the same item for the
pending window, not re-hit-test by position (`controllers/song_select_logic.rs`, the spot
rule). The same holds for any later gesture that compares hits across frames (drag start
item, long press). Also: the panel's "move" SE is played by `MusicPanel::handleInput`
around its own grid call, never by `find_nearest_valid` — a programmatic selection is
silent unless the mod replays it (`touch_controls::semantic`).

## AFP clip bounds: 0x1007 is the node's own flag, 0x1025 includes mask children (2026-12-14)

Reading a named clip's on-screen rectangle through libafp
(`ui_tree::afp_bounds`): `afp_mc_get_param(0x1007)` reports only that node's visible bit — a
child of a hidden parent still reads visible (P2's difficulty slots in a 1-player game), so
check every clip on the path. The own-space bounds `0x1025` are the union of *all* children
including masks: a song-select ten-key key's box ran ~700 px off the panel, and a difficulty
slot's box covered its hidden score / effect children and overlapped both neighbours. Use the
drawn bounds `0x102E` (masks and clip-depth children skipped) and, where the clip holds
decoration, a drawn child (the slot's `base_usr` card). Outline the rects live before
trusting them (`touch_controls.debug_outlines` draws clip targets green). The difficulty list
also scrolls under the finger as the player steps, so its double-tap needs the wheel's spot
rule (`controllers/song_select_panels.rs`).

## GridPanel scroll: rate 0 makes the offset the content position (2026-12-14)

`GridPanel::onUpdate` → `follow_target_offset` lays the children out from scratch every frame,
then eases `offset[axis]` toward `target − cur.pos` at `rate` (+0x120, 0.75) and adds the offset
to every child. Holding the rate at 0 turns the offset into a plain content position: a drag
adds the finger travel to it, and a selection change moves nothing on screen (each item's place
is layout + offset whichever item is current; `update_selection` compensates the ring wrap on
the offset itself). So never model the offset — read `cur.pos − target` live each frame for the
current item's displacement (`controllers/pixel_drag.rs`). Restore the rate as read on every
exit path, and only if it still reads 0. A GridPanel's own Component rect is its layout box, not
what it draws (the folder carousel's is 1280×270 at the canvas origin, cards at y 225–467):
never hit-test or outline a grid by its rect.

## Mac harness: SpiceAPI keypad writes can drop digits; screenshot.sh returns early (2026-12-14)

`cli keypads write 0 1337` at the PIN screen sometimes registers only some digits (and the PIN
screen times out to the title after ~3.5 min). Write one digit at a time and confirm each from a
screenshot of the PIN boxes before the next. `screenshot.sh` prints the path before the JPEG is
written: wait ~1 s before reading it.

## Signature sweep: a harness that fails to compile used to sweep with the old binary (2026-12-15)

`validate_signatures.sh` built the harness with `cargo build … || true` and only checked that a
binary existed, so a compile error in `signatures.rs` printed the errors and then reported ALL
GREEN from the previous build's binary. It now refuses (second, checked build). Also: a new
derivation that misses on EVERY build is not a "gap" — the sweep stays green. Grep the per-build
logs (`target/sig_harness/out/*.log`) for the new value names before calling a derivation swept.

## Mod-menu TextWidgets: `‹` `›` are not safe glyphs (2026-12-15)

The game's KBF fonts differ in coverage: `2d_font_system`, the songtitle, player and rival fonts
have U+2039/U+203A, but `2d_font_ui` and `2d_font_ark_system` do not, and the font a TextWidget
uses is a captured pointer of unknown identity. Use ASCII `<` `>` (present in every font; the
PLAYER selector already draws them). Check any non-ASCII glyph with the KBF reader in
`scripts/gen_title_glyph_table.py` (`font_codes`) against every `data/arc/2d_font_*.arc` first.

## Ark TEST menu: never write a disabled Instance-menu row; the first draw after a node change is stale (2026-12-15)

`ArkTestModeInstance::activateItem` (main menu, I/O CHECK) steps the cursor by the frame's press
delta and repeats while the item is missing / disabled — with no press on such a row it never
returns (the game thread hangs). Its predicate is exactly what `updateItemColors` draws grey, but
`event_mode` / `game_mode` depend on free play and busy flags that can flip between a capture and
a write, and a red row (the cached cursor) says nothing. Only write a row drawn white with its own
label and a static action, re-checked on the ark thread (`ark_test_menu_logic::
instance_write_safe`). Also: the first draw after a menu → menu switch still uses the previous
node's cached item count / cursor (`field_214` / `field_210`) — only that many rows are drawn,
the old cursor index red; do not read row counts or the cursor from that frame's colours.

## Touch: a controller asking for drag AND swipe gets DragEnd, then Swipe, for one contact (2026-12-15)

`touch_input::gesture` ends a dragged contact whose geometry is a swipe with `DragEnd` and then
that contact's `Swipe`. The touch-controls router closes a contact on `DragEnd`, so before Step 29
it dropped every such Swipe as "not live" — any controller requesting both shapes silently lost
its swipes (gameplay's lane drags would have killed Quick Restart / Fail). The router now keeps
the contact a `DragEnd` just closed (`drag_ended`) for the very next event and delivers its Swipe.
A controller that turns a drag into something else must swallow that trailing Swipe itself
(`gameplay_logic::LaneDrags::swallow_swipe`).

## CoverActor: move the lane cover with two 0x1041 messages, never read the value (2026-12-15)

`CoverActor::onReceiveMessage(0x1041, Δ)` adds Δ (negated for the bottom-only kind 1) to the
player's cover value, clamps (0..100, 0..50 for both covers), writes it through the option setter
and re-places the layers at once — only while the cover is shown. To land on an absolute value
without the Option pointer: send −1000 (kind 1: +1000) then +p (kind 1: −p) in the same update;
only the final placement is drawn. Edges: top `h·p/100`, bottom `h − h·p/100`, `h` = the layer's
`afp_layer_get_info` height (720 live on the Mac).

## A function's `.pdata` entry may be only a piece of it (2026-12-23)

The compiler splits functions whose saved registers vary into several `RUNTIME_FUNCTION` entries; all
but the first have `UNW_FLAG_CHAININFO` in their unwind info. "The function that contains this
string" found by the exception directory alone was the tail of `LibComm::Init`, which held one of its
two classifier calls: the count matched on all eight builds, and the wrong call was patched. Join
chained entries before counting anything (`core::battle_sites::Functions::read`).

## The battle's play sequence is another class with other offsets (2026-12-23)

`MatchingDancePlaySequence` (canonical scene 52) keeps its song basename at `+0x98`, not `+0xA0`, and
numbers its steps differently (9 = play start, 11 = in song). `song_reset::dps_step()` never answers for
it, on purpose: its callers write into the sequence. For reading use `song_reset::play_step()` and
`basename_of()`. A `std::string` read at the wrong offset can pass for one with a heap pointer.

## `DDR_DISABLE_AUTOPLAY_MARK=1` makes a cabinet battle only in a room (2026-12-23)

It allows autoplay in battle, so the public queue is closed to it: without a ROOM CODE the BATTLE row
stays dark. One WARN at boot says so.
