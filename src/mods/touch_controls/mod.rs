//! Touch Controls — the game's own UI driven by touch and mouse.
//!
//! Default **OFF** (`DEFAULT_OFF_MODS`), cabinet-wide (design R1) — and
//! forced ON while `smx-hardware` is enabled (`mod_toggles::
//! FORCED_DEPENDENCIES`, R101: an SMX cabinet is operated by its
//! touchscreen; the SMX touch overlay is retired and this mod's touch pad
//! replaces it, R100). On enable it reads the `touch_controls` config
//! section ([`settings`]; absent pad / grace keys start from the retired
//! overlay's `smx_hardware` keys), sets `touch_input`'s recognizer
//! parameters, declares itself to `input_manager` as a menu and pinpad
//! producer, starts the [`router`] (the `touch_input` consumer) and
//! registers its GLOBAL SETTINGS rows.
//!
//! **Recognizer parameters.** While this mod is enabled its section sets
//! `touch_input`'s `GestureParams` (graces, slops, long press, fling,
//! `mouse_is_touchscreen` — defaulting to true when `smx-hardware` is
//! enabled: the SMX IR frame usually reaches the game as a mouse); the
//! "Lift Grace" row is the IR-flutter absorber the SMX overlay's "Touch
//! Debounce" row used to be (its value migrates).
//!
//! **Touch pad look.** "Pad Scale", "Pad Opacity" and "Pad Arrows" (DLL
//! keys `pad_scale`, `pad_opacity`, `pad_arrows`) act live on the touch pad
//! and the operator-menu clusters ([`pad::set_look`]).
//!
//! **Utility rows** ([`utility_rows`], sweep G-P0-1 / G-P2-7): GLOBAL SETTINGS
//! action rows "Insert Coin", "Service Credit" and "Open Test Menu" — shown
//! only while the operator-only key **`operator_actions`** is set, outside the
//! test menu and where `input_manager`'s ark operator seam exists — and "End
//! Session" (song select, a session active; `quick_logout`'s own trigger).
//! The test-menu row and End Session close the mod menu first.
//!
//! **`log_input`** (operator-only key) switches `touch_input`'s delivery /
//! gesture trace and the router's traces; `DDR_TOUCH_PROBE=1` still turns it
//! on regardless. **`debug_input_file`** (operator-only) switches on
//! `touch_input`'s debug synthetic contact source (`touch_debug_input.txt`,
//! driven by `scripts/game_nav/click.sh` & co.; `DDR_TOUCH_DEBUG_INPUT=1`
//! too). **`debug_outlines`** / **`debug_tap_log`** (operator-only) switch
//! the UI-tree diagnostics ([`diagnostics`]): outlines of the game's
//! Component rectangles and a per-touch hit log; **`afp_inspector`**
//! (operator-only, R59) logs the libafp clip path under each tap (original
//! libafp only — inert with one INFO line on any other AFP runtime).
//!
//! **Ownership.** This mod owns no game hook and no window subclass: input
//! comes from `services::touch_input` (which owns the subclass; the
//! [`router`] is its consumer), UI geometry from `services::ui_tree`, button
//! presses go through `input_manager`'s menu / pinpad producer API, and
//! drawing through `overlay_draw`'s topmost emitter list (touch widgets at
//! order 40, feedback at 50, the operator diagnostics at 90 — later orders
//! draw on top).
//!
//! **Threads.** Everything after capture runs on the game thread: the
//! router's consumer callback (from the `touch_input` drain in the frame
//! pump), its frame callback (controller ticks, the actuation drain) and the
//! topmost emitters. The mod-menu rows' `on_change` runs wherever the menu
//! does and only edits the live settings and the shared atomics.
//!
//! **Degradation.** `input_manager` unavailable → the mod stays inactive
//! (one WARN). `ui_tree` unresolved → the song-select controller never
//! accepts (song select ignores touch); tap-to-advance, gameplay gestures
//! and the mod menu keep working. Missing optional derivations narrow one
//! feature each with one WARN or `ready` flag: the move / folder-switch
//! sounds go silent, pixel-follow falls back to row-stepped motion, clip
//! targets (difficulty slots, legend keys) stay inert without libafp's
//! exports, the feedback atlas falls back to untextured shapes. Controller
//! callbacks are panic-contained (a contained panic resets the controller).
//!
//! Modules:
//! - `router` — gates, scene / mod-menu orphaning, attribution, controller
//!   selection; the mod menu owns touch while open (`mod_menu::touch`), and
//!   either upper hot corner (`corner`, R33 / R71) toggles it in any scene.
//!   While the ark's operator (TEST) menu runs (`services::cabinet`'s
//!   `arkGetCurrentMode` = 4, any scene) only `controllers::operator`'s
//!   buttons (R68 / R84: the SMX-style menu-button cluster), the
//!   menu's own rows (R85 / R90, `services::ark_test_menu`) and its button
//!   hint lines (R91) act: corners, pads and controllers are off.
//! - `pad` — the per-side touch pad (R70 / R80 / R92 / R100: the retired SMX
//!   overlay's set — HIDE OVERLAY, INSERT CARD, the pinpad 0–9 / 00 / blank —
//!   its geometry in pure `pad_model` and art in the generated `pad_atlas`,
//!   the PIN step's CLEAR / CANCEL, optional arrows), toggled by the lower
//!   hot corners, auto-shown on PIN steps, private (R41; + pure
//!   `pad_logic`). Operator keys `p1card` / `p2card` (else the
//!   `smx_hardware` ones), `pin_pad_shuffle`.
//! - `training_pad` — the training-marker pad (A / RESET / B = pinpad
//!   4 / 5 / 6), toggled by the lower hot corners in gameplay while
//!   `training-mode` is enabled (+ pure `training_pad_logic`).
//! - `controllers` — the `Controller` trait; in the router's selection
//!   order `gameplay` (R30–R32 swipes / double-taps; the opt-in lane-cover
//!   drag / toggle, R94 via `services::lane_cover`), `advance` (R20),
//!   `results` (R57), `entry` (R60–R66, R72, R73: e-amusement entry, the
//!   PIN step, dancer name / region), `mode_select` (R55; hands a payment
//!   window to `payment`, R67 / R74), `language` (R56), `song_select`
//!   (R21–R29, R54 pixel-follow, D34 difficulty-list motion), `break_time`
//!   (R58); the overlays song select and break time delegate to —
//!   `options` (R50, the shared `OptionsOverlay`), `filter` (R51), sort
//!   (R52, a song-select target), `stage_skip` (R53) — the pixel-follow drag
//!   (`pixel_drag`, one held grid process-wide), and `operator` (R68, run
//!   by the router's operator gate, not the list).
//! - `actuation` — the command queue and its executor (button presses,
//!   grid selection, `After`).
//! - `semantic` — game routines behind commands (move / folder-switch
//!   sounds, component keys, the filter walk-back).
//! - `diagnostics` — rect outlines, the tap logger and the libafp inspector
//!   (operator-only; R59).
//! - `feedback` — ripples, press highlights and the software cursor (R37,
//!   R38; topmost order 50), art from the generated `feedback_atlas`.
//! - `widgets` — the touch-widget layer (R42; topmost order 40): mod-drawn
//!   tap targets declared by the active controller, art from the generated
//!   `widget_atlas` (+ pure `widgets_logic`: specs, hit test, pressed flash,
//!   layout helpers).
//! - `attribution`, `corner`, `feedback_logic`, `focus`, `gates`,
//!   `pad_logic`, `pad_model`, `settings`, `training_pad_logic`, `utility_rows`,
//!   `widgets_logic` — pure and
//!   `crate::`-free (`scripts/validate_touch_controls.sh`).

pub mod actuation;
pub mod attribution;
pub mod controllers;
pub mod corner;
pub mod diagnostics;
pub mod feedback;
mod feedback_atlas;
pub mod feedback_logic;
pub mod focus;
pub mod gates;
pub mod pad;
mod pad_atlas;
pub mod pad_logic;
pub mod pad_model;
mod router;
pub mod semantic;
pub mod settings;
pub mod training_pad;
pub mod training_pad_logic;
pub mod utility_rows;
mod widget_atlas;
pub mod widgets;
pub mod widgets_logic;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use crate::mods::mod_trait::{mod_enabled_in_config, Mod, ModContext};
use crate::mods::{config as mod_config, mod_menu, quick_logout, smx_hardware};
use crate::services::input_manager::{self, OperatorInput};
use crate::services::touch_input::{self, GestureParams};
use crate::services::{ark_test_menu, lane_cover};
use crate::services::{cabinet, scene_manager};
use crate::types::scenes::scene;
use crate::{log_info, log_warn};
use settings::SmxLegacy;

use settings::TouchSettings;
use utility_rows::UtilityRow;

static ACTIVE: AtomicBool = AtomicBool::new(false);
/// Live settings (mod-menu rows edit them).
static LIVE: Mutex<Option<TouchSettings>> = Mutex::new(None);
/// The section as read at enable (operator keys carried through).
static SNAPSHOT: Mutex<Option<serde_json::Value>> = Mutex::new(None);
/// Mirror of the live `right_click_back` (read on the game thread).
static RIGHT_CLICK_BACK: AtomicBool = AtomicBool::new(true);
/// Mirror of the live `gameplay_gestures` (read on the game thread).
static GAMEPLAY_GESTURES: AtomicBool = AtomicBool::new(true);
/// Mirror of the live `gameplay_lane_gestures` (read on the game thread).
static GAMEPLAY_LANE_GESTURES: AtomicBool = AtomicBool::new(false);
/// The operator key `operator_actions` as read at enable (never written).
static OPERATOR_ACTIONS: AtomicBool = AtomicBool::new(false);

const MOD_ID: &str = "touch-controls";

/// Row keys of the TOUCH CONTROLS section (removed on disable).
const MENU_ROW_KEYS: [&str; 11] = [
    "touch_feedback",
    "touch_cursor",
    "touch_right_click_back",
    "touch_mouse_is_touchscreen",
    "touch_lift_grace",
    "touch_mouse_lift_grace",
    "touch_gameplay_gestures",
    "touch_gameplay_lane_gestures",
    "touch_pad_scale",
    "touch_pad_opacity",
    "touch_pad_arrows",
];

/// "Right-click = Back" (R28): a secondary click presses pinpad 7.
pub fn right_click_back() -> bool {
    RIGHT_CLICK_BACK.load(Ordering::Acquire)
}

/// "Gameplay Gestures" (R30): swipes and double-taps during a song.
pub fn gameplay_gestures() -> bool {
    GAMEPLAY_GESTURES.load(Ordering::Acquire)
}

/// "Lane Cover Gestures" (sweep G-P2-6, R94, opt-in): during a song a
/// vertical drag puts the lane cover's edge under the finger, a two-finger
/// tap shows / hides it.
pub fn gameplay_lane_gestures() -> bool {
    GAMEPLAY_LANE_GESTURES.load(Ordering::Acquire)
}

fn gesture_params(s: &TouchSettings) -> GestureParams {
    GestureParams {
        tap_slop: s.tap_slop_px,
        mouse_slop: s.mouse_slop_px,
        long_press_ms: s.long_press_ms,
        fling_min: s.fling_min_px_s,
        grace_touch_ms: s.lift_grace_ms,
        grace_mouse_ms: s.mouse_lift_grace_ms,
        mouse_is_touchscreen: s.mouse_is_touchscreen,
        wheel_rows_per_notch: s.wheel_rows_per_notch,
    }
}

/// Write the whole section from the live settings (file write only).
fn persist(live: &TouchSettings) {
    let snapshot = SNAPSHOT.lock().ok().and_then(|s| s.clone());
    mod_config::save_json_key(
        "touch_controls",
        settings::section_json(live, snapshot.as_ref()),
    );
}

/// Edit the live settings, re-apply the recognizer parameters and persist.
fn update(edit: impl FnOnce(&mut TouchSettings)) {
    let live = {
        let Ok(mut guard) = LIVE.lock() else {
            return;
        };
        let Some(live) = guard.as_mut() else {
            return;
        };
        edit(live);
        *live
    };
    RIGHT_CLICK_BACK.store(live.right_click_back, Ordering::Release);
    GAMEPLAY_GESTURES.store(live.gameplay_gestures, Ordering::Release);
    GAMEPLAY_LANE_GESTURES.store(live.gameplay_lane_gestures, Ordering::Release);
    feedback::configure(live.feedback, live.cursor);
    pad::set_look(live.pad_scale, live.pad_opacity, live.pad_arrows);
    if ACTIVE.load(Ordering::Acquire) {
        touch_input::set_params(gesture_params(&live));
    }
    persist(&live);
}

fn register_menu_rows(s: &TouchSettings) {
    let on_off =
        |key: &str, label: &str, hint: &str, initial: bool, f: fn(&mut TouchSettings, bool)| {
            mod_menu::register_enum_row(mod_menu::EnumRowSpec {
                key: key.to_string(),
                label: label.to_string(),
                hint: hint.to_string(),
                parent_row_key: Some(MOD_ID.to_string()),
                values: vec![0, 1],
                labels: vec!["OFF".to_string(), "ON".to_string()],
                initial_value: initial as i32,
                on_change: Arc::new(move |v| update(|s| f(s, v != 0))),
            });
        };
    let grace =
        |key: &str, label: &str, hint: &str, initial: u32, f: fn(&mut TouchSettings, u32)| {
            mod_menu::register_scalar_row(mod_menu::ScalarRowSpec {
                key: key.to_string(),
                label: label.to_string(),
                hint: hint.to_string(),
                parent_row_key: Some(MOD_ID.to_string()),
                min: 0,
                max: settings::MAX_GRACE_MS as i32,
                step_fine: 25,
                step_coarse: 100,
                initial: initial as i32,
                on_change: Arc::new(move |v| {
                    update(|s| f(s, v.clamp(0, settings::MAX_GRACE_MS as i32) as u32))
                }),
            });
        };
    on_off(
        MENU_ROW_KEYS[0],
        "Touch Feedback",
        "Ripples and press highlights where you touch.",
        s.feedback,
        |s, v| s.feedback = v,
    );
    on_off(
        MENU_ROW_KEYS[1],
        "Mouse Cursor",
        "Show a cursor while a mouse is used.",
        s.cursor,
        |s, v| s.cursor = v,
    );
    on_off(
        MENU_ROW_KEYS[2],
        "Right-click = Back",
        "A right click goes back (pinpad 7) on song select.",
        s.right_click_back,
        |s, v| s.right_click_back = v,
    );
    on_off(
        MENU_ROW_KEYS[3],
        "Mouse Is a Touchscreen",
        "Treat the mouse as a touch frame (touch lift grace and slop). On for touch frames that report as a mouse.",
        s.mouse_is_touchscreen,
        |s, v| s.mouse_is_touchscreen = v,
    );
    grace(
        MENU_ROW_KEYS[4],
        "Lift Grace",
        "Touch lift grace (ms): a re-touch this soon after lifting continues the same touch (IR-frame flutter on SMX cabinets). 0 = off.",
        s.lift_grace_ms,
        |s, v| s.lift_grace_ms = v,
    );
    grace(
        MENU_ROW_KEYS[5],
        "Mouse Lift Grace",
        "Lift grace (ms) for a mouse that is not a touchscreen. 0 = off.",
        s.mouse_lift_grace_ms,
        |s, v| s.mouse_lift_grace_ms = v,
    );
    on_off(
        MENU_ROW_KEYS[6],
        "Gameplay Gestures",
        "Swipes and double-taps during a song (Quick Restart / Fail, Training scrub).",
        s.gameplay_gestures,
        |s, v| s.gameplay_gestures = v,
    );
    on_off(
        MENU_ROW_KEYS[7],
        "Lane Cover Gestures",
        "During a song: drag up / down on your half to put the lane cover's edge under your finger; a two-finger tap (or right click) shows / hides it.",
        s.gameplay_lane_gestures,
        |s, v| s.gameplay_lane_gestures = v,
    );
    let percent = |key: &str,
                   label: &str,
                   hint: &str,
                   (min, max): (i32, i32),
                   initial: i32,
                   f: fn(&mut TouchSettings, i32)| {
        mod_menu::register_scalar_row(mod_menu::ScalarRowSpec {
            key: key.to_string(),
            label: label.to_string(),
            hint: hint.to_string(),
            parent_row_key: Some(MOD_ID.to_string()),
            min,
            max,
            step_fine: 5,
            step_coarse: 25,
            initial,
            on_change: Arc::new(move |v| update(|s| f(s, v.clamp(min, max)))),
        });
    };
    percent(
        MENU_ROW_KEYS[8],
        "Pad Scale",
        "Touch pad size (%): the pad and the TEST-menu buttons grow from their screen corners toward the center.",
        settings::PAD_SCALE_RANGE,
        s.pad_scale,
        |s, v| s.pad_scale = v,
    );
    percent(
        MENU_ROW_KEYS[9],
        "Pad Opacity",
        "How opaque the touch pad and the TEST-menu buttons draw (%).",
        settings::PAD_OPACITY_RANGE,
        s.pad_opacity,
        |s, v| s.pad_opacity = v,
    );
    on_off(
        MENU_ROW_KEYS[10],
        "Pad Arrows",
        "Add UP / DOWN / LEFT / RIGHT / START buttons to the touch pad (in that player's bottom corner).",
        s.pad_arrows,
        |s, v| s.pad_arrows = v,
    );
}

/// The ark input behind an operator row.
fn operator_input(row: UtilityRow) -> Option<OperatorInput> {
    match row {
        UtilityRow::InsertCoin => Some(OperatorInput::Coin),
        UtilityRow::ServiceCredit => Some(OperatorInput::Service),
        UtilityRow::OpenTestMenu => Some(OperatorInput::Test),
        UtilityRow::EndSession => None,
    }
}

/// Whether a utility row is shown now (its `visible_if`; under the menu's
/// state lock — atomics and the ark mode query only).
fn utility_row_visible(row: UtilityRow) -> bool {
    match operator_input(row) {
        Some(input) => utility_rows::operator_row_visible(
            row,
            OPERATOR_ACTIONS.load(Ordering::Acquire),
            cabinet::test_menu_active(),
            input_manager::operator_injection_state(input),
        ),
        None => utility_rows::end_session_visible(
            quick_logout::end_session_ready(),
            scene_manager::current_scene() == scene::SONG_SELECT,
            quick_logout::session_fired(),
            quick_logout::session_entered(),
        ),
    }
}

/// Fire a utility row (the menu input thread; no menu lock held). The
/// test-menu row and END SESSION close the menu first — both hand the
/// screen to the game.
fn utility_row_activated(row: UtilityRow) {
    // Re-check: the row may have been painted before its gate closed.
    if !utility_row_visible(row) {
        log_info!(
            "TouchControls: {} ignored -- no longer available",
            row.label()
        );
        return;
    }
    match row {
        UtilityRow::InsertCoin => {
            input_manager::request_operator_pulse(OperatorInput::Coin);
        }
        UtilityRow::ServiceCredit => {
            input_manager::request_operator_pulse(OperatorInput::Service);
        }
        UtilityRow::OpenTestMenu => {
            mod_menu::close_menu();
            input_manager::request_operator_pulse(OperatorInput::Test);
        }
        UtilityRow::EndSession => {
            mod_menu::close_menu();
            if quick_logout::request_end_session() {
                log_info!("TouchControls: End Session requested from the mod menu");
            }
        }
    }
}

/// The operator and session action rows (sweep G-P0-1, G-P2-7).
fn register_utility_rows() {
    for row in UtilityRow::ALL {
        mod_menu::register_action_row(mod_menu::ActionRowSpec {
            key: row.key().to_string(),
            label: row.label().to_string(),
            hint: row.hint().to_string(),
            parent_row_key: Some(MOD_ID.to_string()),
            text: row.text().to_string(),
            visible_if: Some(Arc::new(move || utility_row_visible(row))),
            on_activate: Arc::new(move || utility_row_activated(row)),
        });
    }
}

/// The touch pad's config: card ids from this section, else the
/// `smx_hardware` ones (never logged).
fn pad_config(section: Option<&serde_json::Value>, s: &TouchSettings) -> pad::PadConfig {
    let ids = settings::card_ids(section, smx_hardware::card_ids());
    let mut cards = [None; 2];
    for (side, (id, card)) in ids.iter().zip(cards.iter_mut()).enumerate() {
        let Some(id) = id else {
            continue;
        };
        *card = pad_model::parse_card_id(id);
        if card.is_none() {
            log_warn!(
                "TouchControls: P{} card id is not 16 hex chars -- touch pad INSERT CARD off",
                side + 1
            );
        }
    }
    pad::PadConfig {
        shuffle: s.pin_pad_shuffle,
        cards,
    }
}

/// The retired SMX overlay's values in the `smx_hardware` section (the
/// starting values of `pad_scale` / `pad_opacity` / `lift_grace_ms`).
fn smx_legacy(config: Option<&mod_config::ConfigFile>) -> SmxLegacy {
    let Some(smx) = config.and_then(|c| c.smx_hardware.as_ref()) else {
        return SmxLegacy::default();
    };
    SmxLegacy {
        overlay_scale: smx.overlay_scale,
        overlay_opacity: smx.overlay_opacity,
        touch_debounce_ms: smx.touch_debounce_ms,
    }
}

pub struct TouchControlsMod;

impl TouchControlsMod {
    pub fn new() -> Self {
        Self
    }
}

impl Mod for TouchControlsMod {
    fn id(&self) -> &str {
        MOD_ID
    }

    fn name(&self) -> &str {
        "Touch Controls"
    }

    fn description(&self) -> &str {
        "Tap, drag and click the game's own screens with a touchscreen or mouse"
    }

    fn required_signatures(&self) -> &[&str] {
        &[]
    }

    fn init(&mut self, ctx: &ModContext) -> bool {
        semantic::init(ctx.signatures);
        ark_test_menu::init(ctx.signatures);
        lane_cover::init(ctx.signatures);
        true
    }

    fn enable(&mut self) {
        if !input_manager::is_available() {
            log_warn!("TouchControls: input_manager unavailable -- mod inactive");
            return;
        }
        let config = mod_config::get();
        let smx_enabled = config
            .map(|c| mod_enabled_in_config(&c.mods, "smx-hardware"))
            .unwrap_or(false);
        let section = config.and_then(|c| c.touch_controls.clone());
        let legacy = smx_legacy(config);
        let s = settings::load_migrating(section.as_ref(), smx_enabled, &legacy);
        let migrated = settings::migrates(section.as_ref(), &legacy);
        let pad_cfg = pad_config(section.as_ref(), &s);
        if let Ok(mut snap) = SNAPSHOT.lock() {
            *snap = section;
        }
        if let Ok(mut live) = LIVE.lock() {
            *live = Some(s);
        }
        RIGHT_CLICK_BACK.store(s.right_click_back, Ordering::Release);
        GAMEPLAY_GESTURES.store(s.gameplay_gestures, Ordering::Release);
        GAMEPLAY_LANE_GESTURES.store(s.gameplay_lane_gestures, Ordering::Release);
        OPERATOR_ACTIONS.store(s.operator_actions, Ordering::Release);
        pad::set_look(s.pad_scale, s.pad_opacity, s.pad_arrows);

        touch_input::set_params(gesture_params(&s));
        touch_input::set_log_input(s.log_input || touch_input::env_log_input());
        touch_input::set_debug_input(s.debug_input_file);

        input_manager::request_menu_injection();
        input_manager::request_pinpad_injection();
        input_manager::request_operator_injection();
        ark_test_menu::request();
        lane_cover::request();
        router::activate(pad_cfg);
        diagnostics::configure(s.debug_outlines, s.debug_tap_log, s.afp_inspector);
        feedback::activate(s.feedback, s.cursor);
        widgets::activate();
        register_menu_rows(&s);
        register_utility_rows();
        if migrated {
            // Record the retired SMX overlay's scale / opacity / debounce
            // here: the `smx_hardware` writer no longer carries them.
            persist(&s);
            log_info!("TouchControls: pad scale / opacity / lift grace taken from the old SMX overlay settings");
        }

        ACTIVE.store(true, Ordering::Release);
        log_info!(
            "TouchControls: enabled (mouse_is_touchscreen={}, lift_grace={} ms, mouse_lift_grace={} ms, pad scale={}% opacity={}% arrows={}, log_input={}, operator_actions={})",
            s.mouse_is_touchscreen,
            s.lift_grace_ms,
            s.mouse_lift_grace_ms,
            s.pad_scale,
            s.pad_opacity,
            s.pad_arrows,
            touch_input::log_input(),
            s.operator_actions
        );
    }

    fn disable(&mut self) {
        mod_menu::remove_rows_for(&MENU_ROW_KEYS);
        let utility_keys = UtilityRow::ALL.map(UtilityRow::key);
        mod_menu::remove_rows_for(&utility_keys);
        OPERATOR_ACTIONS.store(false, Ordering::Release);
        router::deactivate();
        ark_test_menu::release();
        lane_cover::release();
        diagnostics::shutdown();
        feedback::shutdown();
        widgets::shutdown();
        touch_input::set_params(GestureParams::default());
        touch_input::set_log_input(touch_input::env_log_input());
        touch_input::set_debug_input(false);
        ACTIVE.store(false, Ordering::Release);
        log_info!("TouchControls: disabled");
    }

    fn is_active(&self) -> bool {
        ACTIVE.load(Ordering::Acquire)
    }
}
