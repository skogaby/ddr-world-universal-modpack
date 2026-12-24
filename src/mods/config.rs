//! Centralized config store — the whole `mod-config.json` schema (one
//! `ConfigFile` with a typed section per feature) plus its writers.
//!
//! Read once at boot ([`init`], early in `src/lib.rs`'s init sequence) into a
//! process-lifetime cell; every consumer reads the typed view through
//! [`get`] instead of parsing the file itself. A missing or unparseable file
//! yields defaults (one WARN). Writes go to disk only — the cached view keeps
//! its boot values, so owners mirror live values themselves.
//!
//! Writers (each re-reads the file, replaces its own part, and preserves
//! every other top-level key):
//! - [`save_mod_states`] — the `mods` map (the registry's persisted
//!   toggles; `mod-menu` itself is never written).
//! - [`save_json_key`] — replaces one whole top-level section; the path used
//!   by every DLL-written feature section (`background_dancers`,
//!   `shader_fixes`, `overlay_menu`, `timing_offsets`, …).
//! - [`save_custom_options_values`] — one side's `custom_options.{p1,p2}`
//!   value block (gate keys and the other side kept; skipped when unchanged).
//! - [`migrate_webui_options_to_custom_options`] — one-shot move of the
//!   legacy `webui_options` cache into `custom_options`.
//!
//! Rules:
//! - A `save_json_key` writer replaces its WHOLE section, so it must emit
//!   every key of that section (including operator-set optional keys it does
//!   not edit), or the write drops them.
//! - Operator-only sections (documented as such on their struct) are never
//!   written by the DLL.
//! - Retired keys stay parseable and are ignored (or read only as a
//!   migration source), so old files keep loading.
//! - Which section each writer owns: `.agents/summary/data_models.md`.

use super::folder_expansion::FolderConfig;
use super::series_expansion::SeriesConfig;
use crate::services::avs_layeredfs::LayeredFsConfig;
use crate::{log_info, log_warn};
use once_cell::sync::OnceCell;
use serde::Deserialize;
use std::collections::HashMap;
use std::fs;

#[derive(Deserialize, Clone, Debug)]
pub struct CustomOptionsConfig {
    /// Gates backend-server (network) save/load of custom options. Default true.
    #[serde(default = "default_true")]
    pub persist_network: bool,
    /// Gates offline `mod-config.json` save/load of custom options. Default true.
    #[serde(default = "default_true")]
    pub persist_json: bool,
    /// Optional gamma-correction value applied to the dark lane art in the WebUI
    /// Options previews (Photoshop convention: `> 1.0` brightens, `< 1.0`
    /// darkens, `1.0` identity). When absent, the built-in per-layer default is
    /// used (see `webui_options::discovery`'s lane categories). Tunable here so
    /// operators can match Konami's web preview without a recompile.
    #[serde(default)]
    pub lane_gamma_correction: Option<f32>,
    /// Optional half-width N of the WebUI preview prefetch window: the overlay
    /// keeps `[cur-N, cur+N]` of the FOCUSED cosmetic category's assets loaded
    /// while the options modal is open, so scrolling within the focused row
    /// shows art instantly. Clamped to 0..=10; absent → the built-in default
    /// (see `webui_options::preview_overlay::DEFAULT_WINDOW_N`). Larger = more
    /// resident preview textures (≤ 2N+1 entries, one category at a time).
    #[serde(default)]
    pub preview_window: Option<i32>,
    /// Whether the two BACKGROUND rows' live previews animate (default true).
    /// `false` still shows the focused background — as a static first frame
    /// (the clip is created and left paused) — never blank chrome. For
    /// operators who find the animated previews distracting or want to shave
    /// the (small) per-frame cost of a playing clip while the modal is open.
    #[serde(default)]
    pub animate_backgrounds: Option<bool>,
    /// Operator-defined display order + per-menu placement for the modpack's
    /// custom option rows (both the in-game MODS tab and the overlay menu's
    /// mirror). Array order = display order; each entry names an option id
    /// (case-insensitive; e.g. `"premium_free"`, `"song_speed"`) with
    /// optional `overlay` / `in_game` booleans overriding the option's
    /// registered menu placement (omitted = inherit; both `false` = hidden
    /// everywhere). Listed ids render first, in this order; any registered
    /// option not listed falls to the end (keeping its registration order);
    /// entries matching no registered option are logged once and ignored
    /// (never fatal). Absent or empty ⇒ registration order, no overrides.
    /// Cabinet-wide; read once at boot, so edits take effect on the next
    /// launch. Operator-authored only — the DLL never writes this key.
    /// (Supersedes the retired `row_order` key, which is no longer read and
    /// silently ignored if present.)
    #[serde(default)]
    pub option_menu_settings: Option<Vec<OptionMenuSettingConfig>>,
    // The per-player `p1`/`p2` value blocks co-habit this section but are NOT
    // typed here — they're handled out-of-band via read-modify-write (serde
    // ignores unknown keys, so they don't break the parse).
}

/// One `custom_options.option_menu_settings` entry (serde twin of
/// `custom_options::ordering::OptionMenuSetting`, converted at init).
#[derive(Deserialize, Clone, Debug)]
pub struct OptionMenuSettingConfig {
    /// Option id (case-insensitive).
    pub id: String,
    /// Show in the overlay mod menu (`None` = registration default).
    #[serde(default)]
    pub overlay: Option<bool>,
    /// Show in the in-game options menu (`None` = registration default).
    #[serde(default)]
    pub in_game: Option<bool>,
}

#[derive(Deserialize, Clone, Debug, Default)]
pub struct DiagnosticsConfig {
    #[serde(default)]
    pub profiling: bool,
    /// Boot-only, bounded audio/game-clock observation. Does not change timing.
    #[serde(default)]
    pub audio_sync: bool,
    /// Developer aid: path (relative to the game dir) of an XML fragment of
    /// `<music>` elements appended to `musicdb.xml` inside the `startup.arc`
    /// repack through the LayeredFS member-transform API. Empty/absent = off.
    #[serde(default)]
    pub musicdb_fragment: String,
}

/// Global timing-offset values for the `timing-offsets` mod. These are
/// cabinet-wide (the game publishes them into one process-wide config map), so
/// they live in their own top-level section rather than the per-player
/// `custom_options` cache. Missing keys fall back to the game's stock defaults
/// (SOUND 87, INPUT 28, RENDER 17, BOMB 0). Written immediately on change via
/// `save_json_key`.
#[derive(Deserialize, Clone, Debug)]
pub struct TimingOffsetsConfig {
    #[serde(default = "default_sound_offset")]
    pub sound_offset: i32,
    #[serde(default = "default_input_offset")]
    pub input_offset: i32,
    #[serde(default = "default_render_offset")]
    pub render_offset: i32,
    #[serde(default)]
    pub bomb_frame_offset: i32,
}

impl Default for TimingOffsetsConfig {
    fn default() -> Self {
        Self {
            sound_offset: default_sound_offset(),
            input_offset: default_input_offset(),
            render_offset: default_render_offset(),
            bomb_frame_offset: 0,
        }
    }
}

fn default_sound_offset() -> i32 {
    87
}
fn default_input_offset() -> i32 {
    28
}
fn default_render_offset() -> i32 {
    17
}

/// Config for the `fps-unlock` mod. `presets` are the selectable FPS values
/// shown in the overlay enum row (operator-editable — add oddball refresh rates
/// here); `selected` is the active value, stored as a raw FPS number (not an
/// index). Values above 60 are fullscreen refresh requests; values below 60
/// (floor 10) are frame-limiter caps at the stock refresh
/// (`mods::fps_unlock::pacing::mode_for`). Both have sensible defaults so an
/// absent/partial section still works.
/// Normalization (dedupe / sort / range-clamp / auto-add `selected`) is applied
/// in-memory by the mod, NOT written back — only `selected` is persisted on
/// change (via `save_json_key`), preserving the operator's `presets` array.
#[derive(Deserialize, Clone, Debug)]
pub struct FpsUnlockConfig {
    #[serde(default = "default_fps_presets")]
    pub presets: Vec<i32>,
    #[serde(default = "default_fps_selected")]
    pub selected: i32,
}

impl Default for FpsUnlockConfig {
    fn default() -> Self {
        Self {
            presets: default_fps_presets(),
            selected: default_fps_selected(),
        }
    }
}

fn default_fps_presets() -> Vec<i32> {
    vec![60, 120, 144, 165, 240, 360]
}
/// Stock 60 — enabling the mod is a no-op until the operator picks a higher
/// preset (decided in idea-honing Q4).
fn default_fps_selected() -> i32 {
    60
}

/// Config for the `custom-resolution` mod (DLL-owned section — the overlay
/// rows write the WHOLE section back via `save_json_key`, so every field must
/// round-trip). `output` = the back-buffer size (`"WxH"`; `"1280x720"` is
/// stock; any 16:9 size renders natively at that size; any 4:3 size such as
/// `"640x480"` selects the SD-cabinet present path, rendering at the stock
/// 1280×720). The render size and the AA config are NOT configurable — the
/// plan derives both from the output so the game keeps its cheapest present
/// chain (`mods::custom_resolution::plan` module docs); legacy `render` /
/// `msaa` keys are ignored. `presets` = the RESOLUTION overlay row's choices;
/// `sd_present` = `"crop"` (stock SD behaviour, 960-px centre crop) or
/// `"letterbox"`; `test_menu_scale` = extra multiplier (0.25..=4, default
/// 1.0) on the TEST-menu / hardware-check text and sprite size, which the mod
/// already scales with the output height. All settings apply at the NEXT
/// launch — the D3D device is created once at boot.
#[derive(Deserialize, Clone, Debug)]
pub struct ResolutionConfig {
    #[serde(default = "default_res_output")]
    pub output: String,
    #[serde(default = "default_res_presets")]
    pub presets: Vec<String>,
    #[serde(default = "default_res_sd_present")]
    pub sd_present: String,
    #[serde(default = "default_res_test_menu_scale")]
    pub test_menu_scale: f32,
}

impl Default for ResolutionConfig {
    fn default() -> Self {
        Self {
            output: default_res_output(),
            presets: default_res_presets(),
            sd_present: default_res_sd_present(),
            test_menu_scale: default_res_test_menu_scale(),
        }
    }
}

fn default_res_output() -> String {
    "1280x720".to_string()
}
fn default_res_presets() -> Vec<String> {
    ["640x480", "1280x720", "1920x1080", "2560x1440", "3840x2160"]
        .iter()
        .map(|s| s.to_string())
        .collect()
}
fn default_res_sd_present() -> String {
    "crop".to_string()
}
fn default_res_test_menu_scale() -> f32 {
    1.0
}

fn default_true() -> bool {
    true
}

/// Cabinet-wide dev knobs for the `player-perspective` mod (the per-player
/// OVERHEAD/HALLWAY/DISTANT selection lives in custom_options, NOT here).
/// Operator-edited only — the DLL never writes this section back.
#[derive(Deserialize, Clone, Debug)]
pub struct PlayerPerspectiveConfig {
    /// Hallway focal length `k` in pixels: the receptor-row→horizon
    /// distance of the perspective map (`scale(d) = k / (k + d)`). Smaller =
    /// more aggressive perspective (horizon closer to the receptors).
    #[serde(default = "default_persp_focal")]
    pub hallway_focal: f32,
    /// Draw distance in pre-perspective lane pixels: how far past the
    /// receptor row notes are collected while a side is in a perspective
    /// mode (the value contributed to the cull window). HALLWAY compresses
    /// the approach region onto the screen; DISTANT's receptor realignment
    /// shift pulls content past the stock 720 px bound on screen. Larger =
    /// notes spawn closer to the horizon / further off the entrance edge.
    #[serde(default = "default_persp_draw_distance")]
    pub hallway_draw_distance: f32,
    /// Distant focal length `k` in pixels (the map recedes toward and past
    /// the receptors; the anchor sits mid-field). Containment rule of
    /// thumb: the entrance-edge scale is `distant_zoom · k / (k − h)` with
    /// `h` ≈ half the receptor→screen-edge span (~310 px) — keep that ≤ 1
    /// so the field stays inside the stock lane rectangle.
    #[serde(default = "default_distant_focal")]
    pub distant_focal: f32,
    /// Distant base zoom about the mid-field anchor (StepMania applies 0.9
    /// at full positive tilt). Clamped to 0.1..=1.0 at latch time.
    #[serde(default = "default_distant_zoom")]
    pub distant_zoom: f32,
}

impl Default for PlayerPerspectiveConfig {
    fn default() -> Self {
        Self {
            hallway_focal: default_persp_focal(),
            hallway_draw_distance: default_persp_draw_distance(),
            distant_focal: default_distant_focal(),
            distant_zoom: default_distant_zoom(),
        }
    }
}

fn default_persp_focal() -> f32 {
    1000.0
}
fn default_persp_draw_distance() -> f32 {
    1600.0
}
fn default_distant_focal() -> f32 {
    3000.0
}
fn default_distant_zoom() -> f32 {
    0.9
}

/// Config for the `shader-fixes` mod (runtime shader-container synthesis).
///
/// * `anti_aliasing` — ARROW ANTI-ALIASING (program 0 of the arrow/judge
///   containers uses the index-aware AA pixel shaders). Cabinet-wide, mod
///   menu, next launch.
/// * `dancer_lighting` / `dancer_outlines` / `lit_models` — LEGACY (the
///   2026-09-17 experiment builds). The 3D scene's style moved to
///   `background_dancers.style` / `.outlines` (whole scene, per song); these
///   are read ONLY as migration sources when those keys are absent and are
///   never written back.
#[derive(Deserialize, Clone, Debug)]
pub struct ShaderFixesConfig {
    #[serde(default = "default_true")]
    pub anti_aliasing: bool,
    #[serde(default)]
    pub dancer_lighting: Option<String>,
    #[serde(default)]
    pub dancer_outlines: Option<bool>,
    #[serde(default)]
    pub lit_models: Option<bool>,
}

impl Default for ShaderFixesConfig {
    fn default() -> Self {
        Self {
            anti_aliasing: true,
            dancer_lighting: None,
            dancer_outlines: None,
            lit_models: None,
        }
    }
}

/// Config for the `assist-tick` mod. The section currently holds only a
/// RETIRED key: the pre-mixed tick track derives its timing from game state
/// (the cabinet's `sound_offset` + per-side options), so the old per-tick
/// path's `offset_ms` latency knob no longer exists. The key is still parsed
/// so installs that carry a tuned value (125–150 was typical) get one INFO
/// naming it ignored — it is never reinterpreted, and nothing writes this
/// section back.
#[derive(Deserialize, Clone, Debug, Default)]
pub struct AssistTickConfig {
    /// RETIRED (parse-but-ignore). `Some` ⇒ the key is present in the file
    /// and the mod logs one INFO at enable.
    #[serde(default)]
    pub offset_ms: Option<i32>,
}

/// `song_playback_speed` — Song Playback Speed configuration.
#[derive(Deserialize)]
pub struct SongPlaybackSpeedConfig {
    /// RETIRED (parse-but-ignore). The Step 4 developer-only pre-generated
    /// diagnostic block (`song_code`/`requested_percent`/`xwb_path`) was
    /// replaced by generation driven by the SONG SPEED option. `Some` ⇒ the
    /// key is present in the file and init logs one INFO; the shape is no
    /// longer validated and the value is never used.
    #[serde(default)]
    pub diagnostic: Option<serde_json::Value>,
}

/// Config for the `quick-restart-or-fail` mod.
#[derive(Deserialize, Clone, Debug, Default)]
pub struct QuickRestartConfig {
    /// Delay (milliseconds) between the press-1 restart gesture and the
    /// restarted song's start. `0`/absent = instant (the default). When
    /// set, the field still resets IMMEDIATELY (music stops, notes return
    /// to their pre-song approach), then the song starts after the delay —
    /// a natural-looking countdown for players who want a beat to get back
    /// in position. Clamped to 0..=10000 at use.
    #[serde(default)]
    pub restart_delay_ms: Option<i32>,
}

/// Config for the `training-mode` mod (Step 7 — the amended R12 keys made
/// real): the FF/RW scrub increments in milliseconds per pinpad-9/7 press.
/// Absent keys default to 5000; out-of-range values normalize to
/// 250..=60000 with one INFO at mod enable (see
/// `training_mode::section_math::normalize_scrub_increment_ms`).
/// Operator-edited only — the DLL never writes this section back.
#[derive(Deserialize, Clone, Debug, Default)]
pub struct TrainingModeConfig {
    /// Fast-forward increment per pinpad-9 press (ms).
    #[serde(default)]
    pub ff_increment_ms: Option<i32>,
    /// Rewind increment per pinpad-7 press (ms).
    #[serde(default)]
    pub rw_increment_ms: Option<i32>,
}

/// Config for the `music-wheel-song-length` mod — glyph placement knobs
/// relative to the header card's `bpm_usr` anchor. Calibration aids for
/// cabinet deployment; the defaults are the shipped placement. Operator-
/// edited only — the DLL never writes this section back.
#[derive(Deserialize, Clone, Debug, Default)]
pub struct MusicWheelSongLengthConfig {
    /// X pixel offset from the bpm_usr anchor (SpriteLayer +0xC0).
    #[serde(default)]
    pub offset_x: Option<f64>,
    /// Y pixel offset from the bpm_usr anchor (SpriteLayer +0xC8).
    #[serde(default)]
    pub offset_y: Option<f64>,
    /// Per-glyph spacing in pixels, negative tightens (SpriteLayer +0xE8).
    #[serde(default)]
    pub spacing: Option<f64>,
    /// Fixed glyph scale (SpriteLayer +0xE0).
    #[serde(default)]
    pub scale: Option<f64>,
}

/// Config for the `per-song-judgement-offsets` mod. Operator-edited only —
/// the DLL never writes this section back.
#[derive(Deserialize, Clone, Debug, Default)]
pub struct PerSongJudgementOffsetsConfig {
    /// When true, an options-menu edit of a song's offset by EITHER player
    /// applies to BOTH sides in-sync (both session maps + both CSV columns,
    /// last writer wins). For solo home players without a persisting backend
    /// who swap cabinet sides: adjust once, keep it on either pad. Default
    /// false (per-side edits, the shipped behavior).
    #[serde(default)]
    pub mirror_players: Option<bool>,
}

/// Config for the `non-native-operating-system-support` mod. Operator-edited
/// only — the DLL never writes this section back.
#[derive(Deserialize, Clone, Debug, Default)]
pub struct NonNativeOsSupportConfig {
    /// Background-movie graph handling:
    /// - `"suppress"` (default, and any absent/unknown value): never build
    ///   the DirectShow graph — movies absent, crash-safe under every
    ///   spice2x configuration.
    /// - `"fallback"`: build the real graph; fake the success epilogue only
    ///   when it FAILS. Converted (H.264) movies play; unplayable (VC-1)
    ///   files degrade to no-movie instead of soft-locking. WARNING: this
    ///   runs the crash-prone `RenderFile` path — under Wine/CrossOver it
    ///   requires spice2x `-audiohookdisable` (spice2x's audio wrappers
    ///   crash Wine's builtin `winmm` during DirectShow's audio-renderer
    ///   enumeration).
    #[serde(default)]
    pub movie_mode: Option<String>,
}

/// Config for the `background-dancers` mod (`background_dancers` section).
/// DLL-owned since 2026-09-21: read at mod enable, and every edit of a
/// Background Dancers row in the mod menu rewrites the WHOLE section from
/// the live values (`background_dancers::style::persist_section`).
/// `bpm_sync` / `stop_slow` are the two A3 `ConfigBank` switches of the
/// dancer actor's graph-rate setter; A3 retail shipped `bpm_sync = false`,
/// `stop_slow = true`. Missing section / keys ⇒ both `true`.
#[derive(Deserialize, Clone, Debug)]
pub struct BackgroundDancersConfig {
    /// `MOTION_BPM_DEPENDENCY`: the dance/camera/stage clock runs at
    /// `chart BPM / 120` (the clips are authored at 120 BPM — half a second
    /// of dance per beat), phase-pinned to the chart's measure grid, cuts on
    /// beats. `false` = real time (A3 retail).
    #[serde(default = "default_true")]
    pub bpm_sync: bool,
    /// `MOTION_STOP_SLOW`: while the chart BPM is below 10 (a STOP) the
    /// scene runs at 1/12 speed instead of freezing / racing.
    #[serde(default = "default_true")]
    pub stop_slow: bool,
    /// SCENE STYLE — how the whole 3D scene (stage props AND dancers) is
    /// shaded: `"stock"` (the game's unlit shaders), `"lit"` (a fixed key
    /// light, smooth) or `"cel"` (Dancing Stage Unleashed's toon shading —
    /// its two-band ramp on per-vertex N·L under its default light, since
    /// 2026-09-28). Applied per SONG by re-pointing the render items' material
    /// copies at the synthesized variant containers; additive glows,
    /// translucents, the skydome part and the floor shadow always stay stock.
    /// Absent ⇒ the legacy `shader_fixes.dancer_lighting` / `lit_models`,
    /// else `lit`. Mod menu (GLOBAL SETTINGS, Background Dancers), next song.
    #[serde(default)]
    pub style: Option<String>,
    /// SCENE OUTLINES — Dancing Stage Unleashed's black inverted-hull ink
    /// around every restyled mesh (needs a non-stock style). Absent ⇒ the
    /// legacy `shader_fixes.dancer_outlines`, else `true`. Next song.
    #[serde(default)]
    pub outlines: Option<bool>,
    /// RETIRED 2026-09-28 (the outline width is DSU's own depth-scaled push):
    /// read only to log that it is ignored; the next row edit's whole-section
    /// write drops it.
    #[serde(default)]
    pub outline_px: Option<f32>,
    /// RETIRED 2026-09-28 — see `outline_px`.
    #[serde(default)]
    pub outline_px_stage: Option<f32>,
    /// RETIRED 2026-09-28 (the INK / LAYERED outline styles) — see `outline_px`.
    #[serde(default)]
    pub outline_style: Option<String>,
    /// RETIRED 2026-09-28 (the LAYERED palette) — see `outline_px`.
    #[serde(default)]
    pub outline_layer_colors: Option<Vec<[f32; 3]>>,
    /// CUSTOM DANCERS & STAGES (2026-09-22): also discover community dancers
    /// and stages from the ONE custom-models base
    /// (`data_mods/custom_models/dancers/<Friendly Name>/pl_<key>.arc`,
    /// `data_mods/custom_models/stages/<Friendly Name>/mapset_<key>.arc`,
    /// optional sidecar rlists beside them) and treat them like the stock A3
    /// content: random picks, the two option rows, the live previews. The
    /// catalog and the rows are built once at enable, so this applies at the
    /// NEXT LAUNCH. Default `true` (nothing installed ⇒ nothing discovered).
    #[serde(default = "default_true")]
    pub custom_content: bool,
    /// BACKGROUND MOVIES (2026-09-22): what a song with a background movie
    /// does while the dancers are on — `"off"` (no movie; the 3D stage as on
    /// any other song), `"thumbnail"` (the movie in its small ON window over
    /// the 3D stage), `"stage_screens"` (default since 2026-09-23 — on a
    /// stage with video screens the movie plays ON them, DDR A3's look; any
    /// other stage plays as thumbnail), `"fullscreen"` (the DDR 5th Mix look:
    /// the movie full-screen behind the dancers, the 3D stage and floor
    /// shadows not drawn) or `"movie_only"` (the whole 3D scene hidden while
    /// the movie is drawn — A3's default). Applies to every entered player
    /// whose VIDEO SIZE shows a movie (VIDEO SIZE OFF stays off); the
    /// player's saved VIDEO SIZE is never changed. Absent/unknown ⇒
    /// stage_screens. Mod menu (GLOBAL SETTINGS, Background Dancers), next
    /// song.
    #[serde(default)]
    pub movie_mode: Option<String>,
    /// BIG HEAD (2026-09-27): every dancer's head (the `Head` bone's subtree —
    /// the skinned head and hair, the `head00` / `face01` parts, their
    /// outlines) drawn at 3× about the Head joint, in gameplay and in the
    /// song-select previews. Purely cosmetic. Default `false`. Mod menu
    /// (GLOBAL SETTINGS, Background Dancers — the last row), LIVE: applies on
    /// the next frame. `docs/big_head_mode_feasibility.md`.
    #[serde(default)]
    pub big_head: bool,
}

impl Default for BackgroundDancersConfig {
    fn default() -> Self {
        BackgroundDancersConfig {
            bpm_sync: true,
            stop_slow: true,
            style: None,
            outlines: None,
            outline_px: None,
            outline_px_stage: None,
            outline_style: None,
            outline_layer_colors: None,
            custom_content: true,
            movie_mode: None,
            big_head: false,
        }
    }
}

impl BackgroundDancersConfig {
    /// The effective scene style: `style` when present and parseable, else
    /// the legacy shader_fixes keys, else `lit`. `Err` carries the
    /// unparseable spelling so the caller can WARN once.
    pub fn scene_style(
        &self,
        legacy: Option<&ShaderFixesConfig>,
    ) -> Result<crate::services::avs_layeredfs::shader_layout::SceneStyle, String> {
        use crate::services::avs_layeredfs::shader_layout::SceneStyle;
        if let Some(s) = self.style.as_deref() {
            return SceneStyle::parse(s).ok_or_else(|| s.to_string());
        }
        if let Some(sf) = legacy {
            if let Some(s) = sf.dancer_lighting.as_deref() {
                return SceneStyle::parse(s).ok_or_else(|| s.to_string());
            }
            if sf.lit_models == Some(false) {
                return Ok(SceneStyle::Stock);
            }
        }
        Ok(SceneStyle::Lit)
    }

    /// The effective outlines flag (`outlines`, else the legacy
    /// `shader_fixes.dancer_outlines`, else `true`).
    pub fn scene_outlines(&self, legacy: Option<&ShaderFixesConfig>) -> bool {
        self.outlines
            .or_else(|| legacy.and_then(|sf| sf.dancer_outlines))
            .unwrap_or(true)
    }
}

/// Config for the `ddr-selection` mod (`ddr_selection` section). Seeded at
/// mod enable; ALSO live-editable from the overlay menu's DDR SELECTION
/// section (GLOBAL SETTINGS), which rewrites the whole section
/// (`ddr_selection::settings::persist_section`). Cabinet-wide; applies from
/// the next song.
#[derive(Deserialize, Clone, Debug, Default)]
pub struct DdrSelectionConfig {
    /// Play A3's era cut-in (the big skin-number animation with its `sele_*`
    /// SE) before the legacy stage panel. Default `true` (A3's behaviour);
    /// `false` shows the stage panel straight away (about 6 s sooner).
    #[serde(default)]
    pub era_cutin: Option<bool>,
}

/// Config for the `s-marvelous` mod (`s_marvelous` section). Seeded from
/// here at mod enable; ALSO live-editable from the overlay menu's
/// S-MARVELOUS JUDGEMENT section (GLOBAL SETTINGS), which persists the
/// section back (`save_json_key`). Overlay edits apply next song.
#[derive(Deserialize, Clone, Debug, Default)]
pub struct SMarvelousConfig {
    /// S-Marvelous judgement window in ms (|delta| <= window, inclusive).
    /// Default 12; clamped 1..=16 — stock Marvelous is +/-17 and S-Marvelous
    /// must remain a STRICT subset (a 17 ms window would classify every
    /// Marvelous as S-Marvelous).
    #[serde(default)]
    pub window_ms: Option<i32>,
    /// Gameplay flash word art: `"all_purple"` (fully violet word) or
    /// `"purple_shadow"` (stock white letters, violet extrusion — the
    /// default). Live-editable from the overlay menu's "Judgement Color" row;
    /// the DLL persists the whole section back. Unknown values warn once and
    /// use the default.
    #[serde(default)]
    pub judgement_color: Option<String>,
    /// Receptor feedback on an S-Marvelous hit: `"purple"` (the violet
    /// `JudgeEffectRenderer` burst over the stock white bomb — the default)
    /// or `"white"` (no burst; the receptor shows exactly the stock
    /// Marvelous feedback). Live-editable from the overlay menu's "Receptor
    /// Flash Color" row; applies to the next hit. Unknown values log once
    /// and use the default.
    #[serde(default)]
    pub receptor_flash: Option<String>,
    /// RETIRED (parse-but-ignore, 2026-09-13). The former "Marvelous
    /// Shimmer" ON/OFF row — the stock Marvelous word's additive
    /// `marvelous_ef` pulse is now ALWAYS muted in the dance_judge patch (the
    /// pulse was judged ugly outright). `Some` ⇒ the key is present in the
    /// file and the mod logs one INFO at enable; the DLL never writes it
    /// back, so the next row edit drops it from the section.
    #[serde(default)]
    pub marvelous_shimmer: Option<bool>,
}

/// Config for the `power-user-statistics` mod (`power_user_statistics`
/// section): layout of the realtime gameplay-statistics widgets. Seeded from
/// here at mod enable; ALSO live-editable from the overlay menu's POWER USER
/// STATISTICS section (GLOBAL SETTINGS), which persists the whole section
/// back (`save_json_key`). Cabinet-wide; the offsets are MIRRORED between
/// P1 and P2 (the horizontal offset is signed relative to each side's own
/// screen edge, so one value moves both blocks symmetrically).
///
/// Three LAYOUTS, each with its OWN offsets so repositioning one never
/// disturbs another: `widget_offset_x` / `widget_offset_y` /
/// `widget_alignment` belong to the `"vertical"` side column (the original
/// keys, kept for existing configs); `horizontal_offset_x` /
/// `horizontal_offset_y` belong to the `"horizontal"` bottom line and
/// `top_line_offset_x` / `top_line_offset_y` to the `"top_line"` top line,
/// both with their alignment baked in (OUTER EDGE — a single line has
/// nothing to align about). `widget_layout` picks which is active and
/// `widget_content` which fields show.
#[derive(Deserialize, Clone, Debug, Default)]
pub struct PowerUserStatisticsConfig {
    /// Widget scale in percent of the stock size (all layouts). Default
    /// 100; clamped 50..=150.
    #[serde(default)]
    pub widget_scale_percent: Option<i32>,
    /// `"vertical"` (default — one field per line, a column beside each
    /// playfield), `"horizontal"` (every field on one line along the
    /// bottom edge; the stock CREDIT / PASELI / ONLINE text is hidden while
    /// the line is on screen) or `"top_line"` (the same line along the top
    /// edge; the stock text stays). Unknown values warn once and use the
    /// default.
    #[serde(default)]
    pub widget_layout: Option<String>,
    /// `"detailed"` (default — EX loss, current/max/abs-mean/mean ms error,
    /// calories) or `"streamlined"` (Δ, Max Δ, EX loss, S-Marv when the
    /// S-Marvelous mod is enabled, Marv, Perfect, Great, Good, Miss).
    /// Unknown values warn once and use the default.
    #[serde(default)]
    pub widget_content: Option<String>,
    /// SIDE COLUMN horizontal offset in px from the stock block centre,
    /// POSITIVE = inward (toward the screen centre), negative = outward
    /// (toward that side's edge). Default 0; clamped -80..=600.
    #[serde(default)]
    pub widget_offset_x: Option<i32>,
    /// SIDE COLUMN vertical offset in px from the stock block top, POSITIVE
    /// = down. Default 0; clamped -425..=295.
    #[serde(default)]
    pub widget_offset_y: Option<i32>,
    /// SIDE COLUMN per-line text alignment about each side's anchor x:
    /// `"center"` (default), `"outer"` (P1 left-aligned / P2 right-aligned —
    /// flush toward the screen edges) or `"inner"` (P1 right / P2 left —
    /// biased toward screen centre). Unknown values warn once and use the
    /// default.
    #[serde(default)]
    pub widget_alignment: Option<String>,
    /// BOTTOM LINE horizontal offset in px from the stock corner-text
    /// anchor (P1 x = 10, P2 x = 1270), POSITIVE = inward. Default 0;
    /// clamped -10..=1000 (+630 centres P1's line on screen).
    #[serde(default)]
    pub horizontal_offset_x: Option<i32>,
    /// BOTTOM LINE vertical offset in px from the stock bottom-text row
    /// (y = 700), POSITIVE = down. Default 0; clamped -700..=20.
    #[serde(default)]
    pub horizontal_offset_y: Option<i32>,
    /// TOP LINE horizontal offset in px from the corner anchor (P1 x = 10,
    /// P2 x = 1270 — the bottom line's), POSITIVE = inward. Default 0;
    /// clamped -10..=1000 (+630 centres P1's line on screen).
    #[serde(default)]
    pub top_line_offset_x: Option<i32>,
    /// TOP LINE vertical offset in px from its row under the top edge
    /// (y = 10), POSITIVE = down. Default 0; clamped -10..=710.
    #[serde(default)]
    pub top_line_offset_y: Option<i32>,
}

/// Config for the `smx-hardware` mod (`smx_hardware` section). Operator-
/// edited for the card/gold fields; the light toggles and pad style are
/// ALSO live-editable from the mod menu's SMX HARDWARE section, which
/// persists the whole section back (`save_json_key`). Read once at mod
/// enable (next-launch semantics for the fixed fields). The retired touch
/// overlay's keys (R100) are read only by `touch-controls`, as the starting
/// values of its own pad / grace keys; the DLL never writes them, and
/// `overlay_enabled` is ignored.
#[derive(Deserialize, Clone, Debug, Default)]
pub struct SmxHardwareConfig {
    /// P1's e-Amusement card id (hex string): the touch pad's P1 INSERT
    /// CARD when `touch_controls.p1card` is unset.
    #[serde(default)]
    pub p1card: Option<String>,
    /// P2's e-Amusement card id (hex string).
    #[serde(default)]
    pub p2card: Option<String>,
    /// Retired touch overlay's opacity 0.0..=1.0: `touch_controls.pad_opacity`
    /// starts from it.
    #[serde(default)]
    pub overlay_opacity: Option<f32>,
    /// Retired touch overlay's scale percent: `touch_controls.pad_scale`
    /// starts from it.
    #[serde(default)]
    pub overlay_scale: Option<i32>,
    /// Static pad accent: "gold" (default) or "platinum" (the Platinum
    /// cabinets' silver/chrome). Colors the un-driven pad regions.
    #[serde(default)]
    pub pad_style: Option<String>,
    /// Drive the SMX stage pads' lights from DDR's light output
    /// (default true). Input injection stays active when false.
    #[serde(default)]
    pub output_lights: Option<bool>,
    /// Drive the SMX cabinet's NON-stage lights — marquee, monitor-side
    /// vertical strips, spotlights — from DDR's cabinet lighting
    /// (default true). Independent of `output_lights` since deploy #20.
    #[serde(default)]
    pub output_cabinet_lights: Option<bool>,
    /// Force the game into Gold-Cab light mode (default true). On this
    /// cabinet the game auto-detects a non-GOLD machine type and drives the
    /// SD `arkMDXChangeSatellite` path (cabinet-light colors on the pads,
    /// no per-arrow tape or corners). Forcing GOLD (via in-memory detours on
    /// `arkMDXGetMachineType`/`arkMDXGetPCType`) makes it drive the per-LED
    /// `arkMDXChangeTapeled` + `arkMDXChangeDimlamp` path the SMX map expects.
    /// Operator off-switch for genuine SD/HD cabinets; never written by the DLL.
    #[serde(default)]
    pub force_gold_cabinet: Option<bool>,
    /// Retired touch overlay's release debounce (ms; the IR-frame flutter
    /// absorber): `touch_controls.lift_grace_ms` starts from it.
    #[serde(default)]
    pub touch_debounce_ms: Option<u32>,
}

/// Config for the overlay mod menu (`overlay_menu` section): appearance
/// plus last-position memory. DLL-WRITTEN: the THEME tab and menu close
/// persist the whole section on any change (`save_json_key`), serializing
/// every key each time.
#[derive(Deserialize, Clone, Debug, Default)]
pub struct OverlayMenuConfig {
    /// Built-in theme id (`bubbles` / `terminal` / `waveform` /
    /// `spectrum` / `tunnel` / `xmb` / `squares` / `card_swirl` /
    /// `blobs` / `ps2` / `prime_cube` / `minimal`). Unknown values —
    /// including the retired `arrows` / `wavefield` / `mandelbulb` —
    /// fall back to `bubbles` with one WARN.
    #[serde(default)]
    pub theme: Option<String>,
    /// Whether shader-animated menu backgrounds render (Step 8; the row
    /// exists but is inert until then). Default true.
    #[serde(default)]
    pub animate_background: Option<bool>,
    /// Modal panel opacity percent, 25..=100 snapped to 5 (default 80).
    /// Out-of-range values clamp+snap silently at mod-menu enable.
    #[serde(default)]
    pub opacity: Option<i32>,
    /// Last-position memory (DLL-written at menu close): the tab id
    /// (`mods` / `global_settings` / `player_settings` / `appearance`)
    /// the menu was on when closed. Unknown/missing ⇒ first tab.
    #[serde(default)]
    pub last_tab: Option<String>,
    /// Last-position memory: the stable row key selected on `last_tab`
    /// when closed. Stale/missing keys fall back to the top of the tab.
    #[serde(default)]
    pub last_row: Option<String>,
}

const CONFIG_FILENAME: &str = "mod-config.json";

/// Config for the `gameplay-timing-fixes` mod (design
/// `.agents/scratchpad/2026-09-08-frame-timing/clock-rate-correction/design.md`
/// §6). Boot-only: the engine seams install in the XACT pre-Initialize
/// window, so every key here applies at the NEXT launch. Operator-authored;
/// the DLL never writes it.
#[derive(Deserialize, Clone, Debug)]
pub struct GameplayTimingFixesConfig {
    #[serde(default)]
    pub audio_clock: AudioClockConfig,
    /// Assist-tick alignment (design §10). Ignored when the assist-tick mod
    /// is off. Default true.
    #[serde(default = "default_true")]
    pub assist_tick_alignment: bool,
}

// Hand-written so an ABSENT section gets the same defaults as an empty one
// (a derived `Default` would yield `assist_tick_alignment: false` — which is
// exactly what silently disabled the alignment on the 2026-09-09 CrossOver
// run, whose mod-config.json has no `gameplay_timing_fixes` section).
impl Default for GameplayTimingFixesConfig {
    fn default() -> Self {
        Self {
            audio_clock: AudioClockConfig::default(),
            assist_tick_alignment: default_true(),
        }
    }
}

/// `gameplay_timing_fixes.audio_clock`.
#[derive(Deserialize, Clone, Debug)]
pub struct AudioClockConfig {
    /// `"fit"` (default — the sliding LSQ over the DirectSound play-cursor
    /// staircase drives the in-song count), `"anchor"` (the cursor is read
    /// ONCE per voice to latch the onset error; the song then runs on the
    /// stock tick plus that constant — fixes the 0–10 ms startup error only,
    /// never lets the cursor steer the in-song clock) or `"raw"` (single
    /// newest cursor read; only for platforms whose cursor is smooth).
    /// Unknown ⇒ one WARN + `"fit"`.
    #[serde(default = "default_audio_clock_mode")]
    pub mode: String,
    /// Fit history in seconds (clamped 2..=60).
    #[serde(default = "default_audio_clock_window")]
    pub window_seconds: u32,
    /// Operator tweak added to the mean-preserving latency constant `C` (ms).
    #[serde(default)]
    pub latency_bias_ms: f32,
}

impl Default for AudioClockConfig {
    fn default() -> Self {
        Self {
            mode: default_audio_clock_mode(),
            window_seconds: default_audio_clock_window(),
            latency_bias_ms: 0.0,
        }
    }
}

fn default_audio_clock_mode() -> String {
    "fit".to_string()
}
fn default_audio_clock_window() -> u32 {
    10
}

/// `stepmania_packs` — the StepMania pack loader (`services::stepmania`).
/// Operator-only: read once at `stepmania::early_init`, never written. An
/// absent section means every default below.
#[derive(Deserialize, Clone, Debug)]
pub struct StepmaniaPacksConfig {
    /// Hide injected songs from ALL MUSIC (they stay in the STEPMANIA folder).
    /// Default true: the folder is the only entry point; the VERSION filter
    /// (ALL MUSIC only) then has nothing of ours to show.
    #[serde(default = "default_true")]
    pub exclude_from_all_music: bool,
    /// Byte budget (MiB) of the on-demand bank + jacket cache under
    /// `data_mods/_cache/stepmania/`.
    #[serde(default = "default_stepmania_audio_cache_mb")]
    pub audio_cache_mb: u32,
    /// Auto-sync: the prep tool measures each injected song against its
    /// audio once per source fingerprint (`sync.bin`) and
    /// `services::stepmania::sync_apply` applies the correction at play time
    /// through the game's JUDGEMENT OFFSET (never by changing a file). When
    /// false the tool measures nothing and nothing is applied. (The retired
    /// `index_timeout_s` key is parsed and ignored.)
    #[serde(default = "default_true")]
    pub auto_sync: bool,
    /// `hide_chart` (the only policy today): charts with warps / negative
    /// BPMs / negative stops are not declared.
    #[serde(default = "default_stepmania_gimmick_policy")]
    pub gimmick_policy: String,
    /// Reproduce `#SPEEDS` / `#SCROLLS` display gimmicks for injected songs
    /// (`services::scroll_remap`). Display-only; judgement is untouched
    /// either way. When false the tables are never published.
    #[serde(default = "default_true")]
    pub scroll_gimmicks: bool,
}

impl Default for StepmaniaPacksConfig {
    fn default() -> Self {
        Self {
            exclude_from_all_music: true,
            audio_cache_mb: default_stepmania_audio_cache_mb(),
            auto_sync: true,
            gimmick_policy: default_stepmania_gimmick_policy(),
            scroll_gimmicks: true,
        }
    }
}

fn default_stepmania_audio_cache_mb() -> u32 {
    1024
}
fn default_stepmania_gimmick_policy() -> String {
    "hide_chart".to_string()
}

static CONFIG: OnceCell<ConfigFile> = OnceCell::new();

#[derive(Deserialize)]
pub struct ConfigFile {
    #[serde(default)]
    pub mods: HashMap<String, bool>,
    #[serde(default)]
    pub layeredfs: Option<LayeredFsConfig>,
    #[serde(default)]
    pub series_expansion: Option<SeriesConfig>,
    #[serde(default)]
    pub folder_expansion: Option<FolderConfig>,
    #[serde(default)]
    pub custom_options: Option<CustomOptionsConfig>,
    #[serde(default)]
    pub diagnostics: Option<DiagnosticsConfig>,
    #[serde(default)]
    pub timing_offsets: Option<TimingOffsetsConfig>,
    #[serde(default)]
    pub fps_unlock: Option<FpsUnlockConfig>,
    #[serde(default)]
    pub player_perspective: Option<PlayerPerspectiveConfig>,
    #[serde(default)]
    pub shader_fixes: Option<ShaderFixesConfig>,
    #[serde(default)]
    pub assist_tick: Option<AssistTickConfig>,
    #[serde(default)]
    pub song_playback_speed: Option<SongPlaybackSpeedConfig>,
    #[serde(default)]
    pub quick_restart: Option<QuickRestartConfig>,
    #[serde(default)]
    pub training_mode: Option<TrainingModeConfig>,
    #[serde(default)]
    pub music_wheel_song_length: Option<MusicWheelSongLengthConfig>,
    #[serde(default)]
    pub per_song_judgement_offsets: Option<PerSongJudgementOffsetsConfig>,
    #[serde(default)]
    pub non_native_os_support: Option<NonNativeOsSupportConfig>,
    #[serde(default)]
    pub overlay_menu: Option<OverlayMenuConfig>,
    #[serde(default)]
    pub s_marvelous: Option<SMarvelousConfig>,
    #[serde(default)]
    pub power_user_statistics: Option<PowerUserStatisticsConfig>,
    #[serde(default)]
    pub smx_hardware: Option<SmxHardwareConfig>,
    #[serde(default)]
    pub resolution: Option<ResolutionConfig>,
    #[serde(default)]
    pub gameplay_timing_fixes: Option<GameplayTimingFixesConfig>,
    #[serde(default)]
    pub background_dancers: Option<BackgroundDancersConfig>,
    #[serde(default)]
    pub ddr_selection: Option<DdrSelectionConfig>,
    #[serde(default)]
    pub stepmania_packs: Option<StepmaniaPacksConfig>,
    /// `touch_controls` — the `touch-controls` mod. Kept raw: the mod's
    /// pure settings file (`mods::touch_controls::settings`) parses it and
    /// carries operator-only keys it does not know through every rewrite.
    /// DLL-WRITTEN (GLOBAL SETTINGS rows; the whole section on each edit).
    #[serde(default)]
    pub touch_controls: Option<serde_json::Value>,
    /// `online_battle` — the `online-battle` mod. Kept raw: parsed by
    /// `mods::online_battle::settings`. DLL-WRITTEN (GLOBAL SETTINGS rows; the
    /// whole section on each edit).
    #[serde(default)]
    pub online_battle: Option<serde_json::Value>,
}

/// Initialize the config store. Call once, early in init sequence.
pub fn init() {
    let config = match fs::read_to_string(CONFIG_FILENAME) {
        Ok(contents) => match serde_json::from_str::<ConfigFile>(&contents) {
            Ok(c) => {
                log_info!("Config: loaded {}", CONFIG_FILENAME);
                c
            }
            Err(e) => {
                log_warn!(
                    "Config: failed to parse {}: {} — using defaults",
                    CONFIG_FILENAME,
                    e
                );
                ConfigFile {
                    mods: HashMap::new(),
                    layeredfs: None,
                    series_expansion: None,
                    folder_expansion: None,
                    custom_options: None,
                    diagnostics: None,
                    timing_offsets: None,
                    fps_unlock: None,
                    player_perspective: None,
                    shader_fixes: None,
                    assist_tick: None,
                    song_playback_speed: None,
                    quick_restart: None,
                    training_mode: None,
                    music_wheel_song_length: None,
                    per_song_judgement_offsets: None,
                    non_native_os_support: None,
                    overlay_menu: None,
                    s_marvelous: None,
                    power_user_statistics: None,
                    smx_hardware: None,
                    resolution: None,
                    gameplay_timing_fixes: None,
                    background_dancers: None,
                    ddr_selection: None,
                    stepmania_packs: None,
                    touch_controls: None,
                    online_battle: None,
                }
            }
        },
        Err(_) => {
            log_warn!("Config: {} not found — using defaults", CONFIG_FILENAME);
            ConfigFile {
                mods: HashMap::new(),
                layeredfs: None,
                series_expansion: None,
                folder_expansion: None,
                custom_options: None,
                diagnostics: None,
                timing_offsets: None,
                fps_unlock: None,
                player_perspective: None,
                shader_fixes: None,
                assist_tick: None,
                song_playback_speed: None,
                quick_restart: None,
                training_mode: None,
                music_wheel_song_length: None,
                per_song_judgement_offsets: None,
                non_native_os_support: None,
                overlay_menu: None,
                s_marvelous: None,
                power_user_statistics: None,
                smx_hardware: None,
                resolution: None,
                gameplay_timing_fixes: None,
                background_dancers: None,
                ddr_selection: None,
                stepmania_packs: None,
                touch_controls: None,
                online_battle: None,
            }
        }
    };
    let _ = CONFIG.set(config);
}

/// Check if the config store has been initialized.
pub fn is_available() -> bool {
    CONFIG.get().is_some()
}

/// Get a reference to the parsed config. Returns None if init() hasn't been called.
pub fn get() -> Option<&'static ConfigFile> {
    CONFIG.get()
}

/// Save mod enable/disable states back to the file. Only writes the "mods" key.
/// Preserves all other top-level keys in the file unchanged.
pub fn save_mod_states(states: &HashMap<String, bool>) {
    let filtered: HashMap<&String, &bool> = states
        .iter()
        .filter(|(id, _)| id.as_str() != "mod-menu")
        .collect();

    // Read existing file to preserve non-mods keys
    let mut root = match fs::read_to_string(CONFIG_FILENAME) {
        Ok(s) => {
            serde_json::from_str::<serde_json::Value>(&s).unwrap_or_else(|_| serde_json::json!({}))
        }
        Err(_) => serde_json::json!({}),
    };

    root["mods"] = serde_json::to_value(&filtered).unwrap_or_default();

    match serde_json::to_string_pretty(&root) {
        Ok(json) => {
            if let Err(e) = fs::write(CONFIG_FILENAME, json) {
                log_warn!("Config: failed to save: {}", e);
            } else {
                log_info!("Config: saved mod states");
            }
        }
        Err(e) => log_warn!("Config: failed to serialize: {}", e),
    }
}

/// Map a player side index to its `custom_options` sub-key.
fn side_key(side: u8) -> &'static str {
    if side == 0 {
        "p1"
    } else {
        "p2"
    }
}

/// Write one player side's value block (`p1` or `p2`) into the `custom_options`
/// section, preserving the gate keys (`persist_network`/`persist_json`), the
/// *other* side's block, and all other top-level keys.
///
/// Per-side by design: the ess.dll `save_sender` fires once per carded-out
/// side, so a single-player card-out must not touch the absent player's
/// persisted block (the network path has the same per-side semantics). The
/// other side is preserved straight from the on-disk read.
///
/// Dirty-checked: if the resulting `custom_options` block is byte-identical to
/// what's already on disk, the write is skipped (avoids redundant writes when a
/// card-out produces values identical to those already persisted). Returns
/// `true` if the file was written, `false` if the write was skipped.
///
/// On a file-read failure the existing block is treated as "differs" and the
/// write proceeds (fail-safe toward persisting).
pub fn save_custom_options_values(side: u8, values: serde_json::Value) -> bool {
    let mut root = match fs::read_to_string(CONFIG_FILENAME) {
        Ok(s) => {
            serde_json::from_str::<serde_json::Value>(&s).unwrap_or_else(|_| serde_json::json!({}))
        }
        Err(_) => serde_json::json!({}),
    };

    // Snapshot the existing custom_options block for the dirty-check.
    let old_block = root.get("custom_options").cloned();

    // Ensure custom_options is an object, then set only this side's sub-key.
    // This preserves the gate keys, the other side, and any sibling keys.
    if !root["custom_options"].is_object() {
        root["custom_options"] = serde_json::json!({});
    }
    root["custom_options"][side_key(side)] = values;

    // Dirty-check: skip the write if the block is unchanged.
    if old_block.as_ref() == Some(&root["custom_options"]) {
        return false;
    }

    match serde_json::to_string_pretty(&root) {
        Ok(json) => {
            if let Err(e) = fs::write(CONFIG_FILENAME, json) {
                log_warn!("Config: failed to save custom_options values: {}", e);
                false
            } else {
                true
            }
        }
        Err(e) => {
            log_warn!("Config: failed to serialize custom_options values: {}", e);
            false
        }
    }
}

/// One-shot migration of the legacy `webui_options` offline cache into the
/// `custom_options` section. If a `webui_options` block exists and
/// `custom_options.{p1,p2}` does not yet hold data, copy `webui_options`'s
/// `p1`/`p2` sub-objects under `custom_options` and delete the old
/// `webui_options` key (preserving the gate keys and all other keys).
///
/// Idempotent: once `webui_options` is gone, subsequent runs no-op. Defensive:
/// if `webui_options` is present but not an object (malformed), the key is left
/// in place and a warning is logged rather than discarding data we can't move.
/// Called once during persistence init, before the JSON-load timer is spawned.
pub fn migrate_webui_options_to_custom_options() {
    let contents = match fs::read_to_string(CONFIG_FILENAME) {
        Ok(s) => s,
        Err(_) => return, // no file yet → nothing to migrate
    };
    let mut root = match serde_json::from_str::<serde_json::Value>(&contents) {
        Ok(v) => v,
        Err(_) => return, // unparseable → leave alone, init() already warned
    };

    // Nothing to migrate if the legacy key is absent.
    if root.get("webui_options").is_none() {
        return;
    }

    // Don't clobber existing custom_options p1/p2 data (idempotency guard
    // against a partially-migrated or hand-edited file).
    let already_migrated =
        root["custom_options"]["p1"].is_object() || root["custom_options"]["p2"].is_object();
    if already_migrated {
        // Legacy key lingering alongside already-migrated data: drop it so the
        // migration doesn't keep firing, but don't overwrite the new data.
        if let Some(obj) = root.as_object_mut() {
            obj.remove("webui_options");
        }
        write_root("migration cleanup", root);
        return;
    }

    // Validate the legacy block is an object before moving anything.
    let webui = root["webui_options"].clone();
    if !webui.is_object() {
        log_warn!(
            "Config: webui_options present but not an object — skipping migration, leaving key in place"
        );
        return;
    }

    // Ensure custom_options is an object, then move p1/p2 across.
    if !root["custom_options"].is_object() {
        root["custom_options"] = serde_json::json!({});
    }
    for key in ["p1", "p2"] {
        if webui[key].is_object() {
            root["custom_options"][key] = webui[key].clone();
        }
    }
    if let Some(obj) = root.as_object_mut() {
        obj.remove("webui_options");
    }

    write_root("migrated webui_options → custom_options", root);
    log_info!("Config: migrated webui_options → custom_options.{{p1,p2}}");
}

/// Serialize and write a root JSON value back to the config file, logging on
/// failure. Shared by the migration paths.
fn write_root(context: &str, root: serde_json::Value) {
    match serde_json::to_string_pretty(&root) {
        Ok(json) => {
            if let Err(e) = fs::write(CONFIG_FILENAME, json) {
                log_warn!("Config: failed to write during {}: {}", context, e);
            }
        }
        Err(e) => log_warn!("Config: failed to serialize during {}: {}", context, e),
    }
}

/// Re-read the `custom_options.{p1,p2}` value blocks **from disk** (not the
/// cached `OnceCell`, so it reflects any migration write that happened after
/// `init()`). Returns one `(side, option_id, wire_value)` tuple per cached
/// value. Used by the lazy JSON-load timer to prime the registry.
///
/// A missing file / section, a parse failure, or non-integer values yield an
/// empty (or partial) result rather than an error — JSON load is best-effort.
pub fn read_custom_options_values() -> Vec<(u8, String, i32)> {
    let root = match fs::read_to_string(CONFIG_FILENAME) {
        Ok(s) => match serde_json::from_str::<serde_json::Value>(&s) {
            Ok(v) => v,
            Err(e) => {
                log_warn!(
                    "Config: failed to parse {} for JSON load: {}",
                    CONFIG_FILENAME,
                    e
                );
                return Vec::new();
            }
        },
        Err(_) => return Vec::new(),
    };

    let mut out = Vec::new();
    for (side, key) in [(0u8, "p1"), (1u8, "p2")] {
        if let Some(obj) = root["custom_options"][key].as_object() {
            for (id, val) in obj {
                if let Some(v) = val.as_i64() {
                    out.push((side, id.clone(), v as i32));
                }
            }
        }
    }
    out
}

/// Save an arbitrary JSON value under a top-level key. Preserves all other keys.
pub fn save_json_key(key: &str, value: serde_json::Value) {
    let mut root = match fs::read_to_string(CONFIG_FILENAME) {
        Ok(s) => {
            serde_json::from_str::<serde_json::Value>(&s).unwrap_or_else(|_| serde_json::json!({}))
        }
        Err(_) => serde_json::json!({}),
    };

    root[key] = value;

    match serde_json::to_string_pretty(&root) {
        Ok(json) => {
            if let Err(e) = fs::write(CONFIG_FILENAME, json) {
                log_warn!("Config: failed to save key {}: {}", key, e);
            }
        }
        Err(e) => log_warn!("Config: failed to serialize for key {}: {}", key, e),
    }
}
