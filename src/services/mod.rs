//! Game system integrations — bridges between our hook DLL and DDR World's subsystems.
//!
//! Each service wraps a specific game system and exposes a safe Rust API:
//!
//! - **widget_renderer** — Creates and manages native text/image widgets in the
//!   game's own render pipeline. Handles render list registration, font capture,
//!   and deferred game-thread operations via `run_on_render_thread`.
//!
//! - **texture_resolver** — Resolves texture names (e.g., "paseli_logo") to texture
//!   IDs and UV coordinates using the game's `get_bitmap_info` callback. Must be
//!   called from the game thread.
//!
//! - **scene_manager** — Hooks scene transitions to provide callbacks when the game
//!   changes screens (attract mode, gameplay, menus, etc.). Also supports scene
//!   redirects (e.g., skip intros).
//!
//! - **input_manager** — Polls arcade button state from arkmdxbio2.dll and fires
//!   press/release event callbacks for P1, P2, and operator buttons. Its
//!   producer menu presses are paced by `menu_pacing` (pure).
//!
//! - **bm2d_api** — Typed wrappers around libafp named exports for MovieClip
//!   manipulation (find children, set masks, drive scroll, control visibility).
//!   Also hosts the AFP-layer wrapper set (create/setup/play/destroy raw
//!   layers from a BM2D package) used by the background preview overlay.
//!
//! - **bm2d_package** — On-demand load / lookup / release of BM2D data
//!   packages through the game's own `bm2d::data::Manager` (name-keyed,
//!   refcounted mod-side). Provides the package handles the AFP-layer
//!   wrappers instantiate clips from.
//!
//! - **asset_loader** — On-demand customizer texture loading via the engine's
//!   FileManager → ResourceManager pipeline. Loads an asset `.arc` by path,
//!   resolves the inner PNG's bindable texture handle by bare stem, and
//!   releases it again. Used by the WebUI Options preview overlay.
//!
//! - **afp_patcher** — Hooks AFP stream creation to inject binary patches into
//!   AFP templates at load time (e.g., adding scroll children to filter panels).
//!
//! - **series_filter_scroll** — Drives scroll behavior for the VERSION filter panel
//!   when it overflows. Hooks the panel builder for event-driven activation.
//!
//! - **game_audio** — Mod-owned XACT bank registration and cue playback through
//!   the game's own audio engine. Claims a free sound-bank slot on the game's
//!   audio manager (writing only the slot's bank pointer, never its file id,
//!   which is what makes the bank survive every song load) and plays cues by
//!   name through the game's own sound-effect façade — so a mod sound shares
//!   the music's mix and its exact output latency.
//!
//! - **judge_hook** — Shared single-detour dispatcher for `GamePlayActor::judgeNotes`.
//!   Mods register pre/post-judge callbacks with a priority; the service runs
//!   them in order around the original function call. Prevents the retour
//!   detour-stacking problem when multiple mods need to intercept the judge.
//!
//! - **render_notes_hook** — Shared single-detour dispatcher for
//!   `ArrowRenderer::render_notes` (the per-frame, per-side lane note draw).
//!   Same model as judge_hook. Subscribers: note_types_expansion's mine pass
//!   (post @ Normal) and player_perspective's pass rewrite (pre + post @ Late).
//!
//! - **cull_window** — Multi-contributor extension of the note collector's
//!   (and guideline draw's) 720.0 top culling window via verified disp32
//!   redirects to a mod-owned float slot. Contributors: playfield_styling
//!   (min playfield scale) and player_perspective (hallway draw distance);
//!   effective bound = `max(720, distance)/min(scale, 1)` (multiplicative —
//!   the fill's scale and the perspective map stack).
//!
//! - **scroll_remap** — The ONE owner of the detour on the renderer's
//!   per-note scroll-Y function (`get_offset_y`). Reproduces StepMania's
//!   display-only `#SCROLLS`/`#SPEEDS` gimmicks for injected songs by
//!   remapping the beat delta in and scaling the pixel offset out around
//!   the stock math; passthrough (one atomic load) unless a gimmick song's
//!   tables are published. Fed by `services::stepmania` at gameplay load.
//!
//! - **ssq_path** — The ONE owner of the detour on the game's SSQ path
//!   builder (`build_ssq_path`: basename + difficulty → `<b>.ssq` or
//!   `<b>_N.ssq`). Priority resolver chain: `stepmania::ssq_split` (10,
//!   injected basenames from the index), `split-ssq-auto-discovery` (20,
//!   Rule-A disk index), then the original's stock table. Bad-arg guards
//!   and the opt-in divergence oracle live here; `ssq_path_logic` is the
//!   pure chain.
//!
//! - **custom_options** — Custom player options framework. Mods register option
//!   rows that appear in the game's native options menu (including a mod-owned
//!   Page6 "Mods" tab) with first-class UI, per-player state, change callbacks,
//!   and optional persistence.
//!
//! - **custom_options_persistence** — ess.dll save/load bridge for the custom
//!   options framework. Emits `<mod_*>` kbin children under `<option>` on save
//!   and parses them back on load.
//!
//! - **options_scroll** — Per-(side, page) scroll driver for the options menu.
//!   Activates when a tab's row count exceeds native viewport capacity.
//!
//! - **se_bank_synth** — Pure-CPU synthesis of the assist-tick mod's
//!   pre-mixed tick track in the engine's own container formats: MS-ADPCM
//!   mono encoder, fixed-header one-entry XWB writer (exposing the rewritable
//!   sample segment), SE-profile XSB writer, and the sample-exact clap mixer.
//!   No game ABI — callable from any thread (per-song synthesis runs on a
//!   background thread; the engine calls consuming its output live in
//!   `game_audio` and are game-thread-only).
//!
//! - **score_guard** — Shared taint state for fraudulent (Autoplay) or
//!   incomplete (Quick Failure) score uploads. Owns no detour; fed by the
//!   `autoplay` and `quick_restart_or_fail` mods and read by the
//!   `custom_options_persistence` save trampoline, which enforces the
//!   per-side save policy on the ess.dll profile-save path.
//!
//! - **stage_records** — Shared, fail-closed decode of the per-stage
//!   play-record layout (GameWork global, player_work table, record
//!   base/stride, course record/field offsets) from the
//!   `stage_record_accessor` signature bytes. Consumed by `premium_free`
//!   (stale-record virginise), the logout-save sanitiser in
//!   `custom_options_persistence`, and `quick_logout`'s session gate.
//!
//! - **song_reset** — In-place rewind of the live gameplay run (no actor
//!   teardown): stop + replay the song cue, re-broadcast the engine's own
//!   0x1043/0x1044 song-start protocol (which rebuilds all per-note judge
//!   state at playhead 0), zero the score/combo/judge accumulators and
//!   restore the gauge. Triggered by `quick_restart_or_fail`; the
//!   `request_reset(t_ms)` shape is the Training Mode foundation.
//!
//! - **ident_override** — Always-on software-identity rev override: one
//!   detour on libavs-ea3's `ea3_boot` rewrites the `/ea3/soft/rev` node to
//!   `M` before the eamuse library boots, so every modpack cabinet reports
//!   `MDX:J:F:M:<ext>` on the wire (`model=`), in `/env/profile/soft_id_code`
//!   and on the title screen. No config, fail-open to the stock identity.
//!
//! - **hud_layout_hooks** — The ONE owner of the gameplay `LayoutActor`
//!   marker builder + marker setter detours. Builder pre/post and setter-pre
//!   subscribers (center_arrows_single's lane shift, ddr_selection's legacy
//!   marker post-pass); `set_marker` writes a key through the setter
//!   subscribers so every mod's rewrite composes.
//!
//! - **call_voice_hooks** — The ONE owner of the detour on World's gameplay
//!   announcer (`CallVoiceActor::onUpdate`): announcer_mute's mute predicate
//!   and ddr_selection's A3 announcer override.
//! - **combo_hooks** — The ONE owner of the detours on World's gameplay
//!   `ComboActor`: the digit refresh (s_marvelous' all-S-Marvelous repaint,
//!   refresh POST) and the actor's init / finalize / update / msg
//!   (ddr_selection's legacy A3 combo, which overrides a legacy actor's
//!   refresh / update / combo message so World's code never reaches it).
//!
//! - **bottom_text** — Multi-contributor hide of the bottom-of-screen status
//!   readouts (centre network-status / CREDIT / COIN line, P1/P2 PASELI
//!   corners, attract-idle SOFTWARE/SYSTEM/HARDWARE ID lines). One detour on
//!   the system-HUD renderer that, while any contributor asks, blanks the
//!   eight persistent text objects instead of recomposing them. Contributors:
//!   the `hide-bottom-text` mod (operator toggle) and power_user_statistics'
//!   horizontal readout (needs the stock line gone under its own layout).
//!
//! - **filter_entry_count** — The ONE owner of the detour on the filtersort
//!   per-category entry-count leaf, which bounds each filter category's saved
//!   `u64` round-trip. Contributors override one category each:
//!   series_expansion (VERSION) and improved_song_title_sorting (MUSIC TITLE).
//!
//! - **ready_hold** — Ownership of the DPS READY? dwell timer between dwell
//!   skippers (DDR SELECTION's legacy panel defers) and the one holder
//!   (Background Dancers' flight take-off before the song).
//!
//! - **wheel_cards** — The ONE owner of the song-select wheel-card refresh
//!   detour (`selectmusic_card_refresh`): post-original `CardBound { card,
//!   holder, mcode }` events for s_marvelous' S-MFC lamp badge and the
//!   StepMania prefetch scheduler.
//!
//! - **touch_input** — Touch, pen and mouse input on the 1280×720 canvas.
//!   Owns the only game-window WndProc subclass (window discovery, the
//!   close / force-exit path, the WM_POINTER / WM_TOUCH / mouse source
//!   policy) and drains it once per frame: client → canvas mapping per
//!   present mode, contact tracking with IR lift grace, the gesture
//!   recognizer (tap / long press / drag / fling / swipe / double-tap /
//!   wheel / secondary click), and dispatch to priority-ordered consumers
//!   with claim-on-Down (SMX overlay 0, touch-controls 100). Installs while
//!   a consumer is registered; `log_input` traces deliveries.
//!
//! - **ui_tree** — Reads the game's `sequence::Component` rectangle trees
//!   (song select, mode select, results): bounded, probed, identity-checked
//!   walks, hit tests, the song-select View and live-sequence discovery,
//!   named Flash clip bounds. Read-only; the touch layer's spatial source.
//!
//! - **ark_test_menu** — The ONE owner of the detour on gamemdx's ark draw
//!   callback `drawFont` (per-frame capture of the TEST menu's texts), plus
//!   the TEST menu's property-tree state (current node, items, cursor) read
//!   and its cursor written on the ark thread (an `input_manager` ark-frame
//!   hook). Touch controls' tappable operator rows.
//!
//! - **lane_cover** — The ONE owner of the detour on `CoverActor::onUpdate`
//!   (the lane cover): publishes each player's cover state and moves the
//!   cover to a finger target through the game's own `node_send_message
//!   (0x1041)` inside the actor's update. Touch controls' lane drag (R94);
//!   pure half `lane_cover_logic`.

pub mod afp_patcher;
pub mod analyze_hook;
pub mod ark_operator_logic;
pub mod ark_test_menu;
pub mod ark_test_menu_logic;
pub mod asset_loader;
pub mod audio_clock;
pub mod audio_sync_diag;
pub mod avs_layeredfs;
pub mod battle_net;
pub mod battle_session;
pub mod bm2d_api;
pub mod bm2d_package;
pub mod bottom_text;
pub mod cabinet;
pub mod call_voice_hooks;
pub mod chart_length;
pub mod combo_digits;
pub mod combo_digits_math;
pub mod combo_hooks;
pub mod cull_window;
pub mod custom_options;
pub mod custom_options_persistence;
pub mod filter_entry_count;
pub mod foot_panel_swap;
pub mod game_audio;
pub mod hud_layout_hooks;
pub mod ident_override;
pub mod input_manager;
pub mod judge_hook;
pub mod lane_cover;
pub mod lane_cover_logic;
pub mod menu_pacing;
pub mod mfplat_vih_fix;
pub mod movie_policy;
pub mod movie_sync;
pub mod ntdll_state_shim;
pub mod options_scroll;
pub mod overlay_draw;
pub mod ready_hold;
pub mod render_notes_hook;
pub mod scene3d;
pub mod scene_manager;
pub mod score_guard;
pub mod scroll_remap;
pub mod se_bank_synth;
pub mod selectmusic_highlight;
pub mod series_filter_scroll;
pub mod shutter;
pub mod smx;
pub mod song_list_filter;
pub mod song_rate;
pub mod song_reset;
pub mod ssq_path;
pub mod ssq_path_logic;
pub mod stage_records;
pub mod stepmania;
pub mod texture_resolver;
pub mod toast;
pub mod touch_input;
pub mod ui_tree;
pub mod versus_mirror;
pub mod wheel_cards;
pub mod widget_renderer;

#[cfg(test)]
mod movie_policy_tests;
#[cfg(test)]
mod score_guard_tests;
