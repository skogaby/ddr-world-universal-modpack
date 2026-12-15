//! The `touch_controls` config section (design R3, §5.5).
//!
//! [`load`] reads the section with defaults and clamps; [`section_json`]
//! writes it back whole: the DLL-written keys ([`DLL_KEYS`]) from the
//! live settings, every other key of the enable-time snapshot — the
//! operator-only keys ([`OPERATOR_KEYS`]) and any key a later version adds —
//! carried through unchanged, so a mod-menu edit never drops them.
//! Operator keys absent from the snapshot are never written.
//!
//! `mouse_is_touchscreen` defaults to true when `smx-hardware` is enabled:
//! the SMX IR frame usually reaches the game as a mouse (Wine, mouse-mode
//! frames) and needs the touch lift grace and slop.
//!
//! **Migration from the retired SMX touch overlay (R100).** The touch pad's
//! scale and opacity (`pad_scale` / `pad_opacity`) and the touch lift grace
//! (`lift_grace_ms`), when absent, start from the `smx_hardware` section's
//! old `overlay_scale` / `overlay_opacity` / `touch_debounce_ms`
//! ([`SmxLegacy`], read by [`load_migrating`]), else the defaults. The mod
//! writes its section once at enable when [`migrates`] says an old value
//! was taken, so the values survive the `smx_hardware` writer dropping the
//! old keys. `pad_arrows` (the pad's U / D / L / R /
//! START cluster) was operator-only and is now DLL-written (a row).
//!
//! Pure (`serde_json` only, no `crate::` imports); mounted by
//! `scripts/validate_touch_controls.sh`.

use serde_json::{Map, Value};

/// Keys the DLL writes (every mod-menu edit rewrites all of them).
pub const DLL_KEYS: [&str; 11] = [
    "feedback",
    "cursor",
    "right_click_back",
    "mouse_is_touchscreen",
    "lift_grace_ms",
    "mouse_lift_grace_ms",
    "gameplay_gestures",
    "gameplay_lane_gestures",
    "pad_scale",
    "pad_opacity",
    "pad_arrows",
];

/// Keys only the operator writes (read, carried through, never written).
pub const OPERATOR_KEYS: [&str; 14] = [
    "tap_slop_px",
    "mouse_slop_px",
    "long_press_ms",
    "fling_min_px_s",
    "wheel_rows_per_notch",
    "log_input",
    "debug_input_file",
    "debug_outlines",
    "debug_tap_log",
    "afp_inspector",
    "p1card",
    "p2card",
    "pin_pad_shuffle",
    "operator_actions",
];

/// Lift graces are clamped to this (ms).
pub const MAX_GRACE_MS: u32 = 1000;
/// The touch pad's scale range (percent; 100 = the authored layout) and
/// default (the SMX overlay's).
pub const PAD_SCALE_RANGE: (i32, i32) = (50, 150);
pub const DEFAULT_PAD_SCALE: i32 = 100;
/// The touch pad's opacity range (percent) and default (the SMX overlay's).
pub const PAD_OPACITY_RANGE: (i32, i32) = (10, 100);
pub const DEFAULT_PAD_OPACITY: i32 = 60;

/// The retired SMX overlay's settings (`smx_hardware.overlay_scale` percent,
/// `overlay_opacity` 0..=1, `touch_debounce_ms`): the starting values of
/// `pad_scale`, `pad_opacity` and `lift_grace_ms` while those are absent.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SmxLegacy {
    pub overlay_scale: Option<i32>,
    pub overlay_opacity: Option<f32>,
    pub touch_debounce_ms: Option<u32>,
}

impl SmxLegacy {
    fn pad_scale(&self) -> Option<i32> {
        self.overlay_scale
            .map(|v| v.clamp(PAD_SCALE_RANGE.0, PAD_SCALE_RANGE.1))
    }

    fn pad_opacity(&self) -> Option<i32> {
        self.overlay_opacity
            .filter(|v| v.is_finite())
            .map(|v| ((v * 100.0).round() as i32).clamp(PAD_OPACITY_RANGE.0, PAD_OPACITY_RANGE.1))
    }

    fn lift_grace_ms(&self) -> Option<u32> {
        self.touch_debounce_ms.map(|v| v.min(MAX_GRACE_MS))
    }
}

/// Effective settings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TouchSettings {
    pub feedback: bool,
    pub cursor: bool,
    pub right_click_back: bool,
    pub mouse_is_touchscreen: bool,
    pub lift_grace_ms: u32,
    pub mouse_lift_grace_ms: u32,
    pub gameplay_gestures: bool,
    /// Lane cover by touch during a song (sweep G-P2-6; opt-in).
    pub gameplay_lane_gestures: bool,
    /// The touch pad's (and the operator-menu clusters') scale percent.
    pub pad_scale: i32,
    /// The touch pad's (and the operator-menu clusters') opacity percent.
    pub pad_opacity: i32,
    /// The touch pad's U / D / L / R / START cluster (G-P0-2 / G-P2-11;
    /// the on-screen fallback for menu buttons, R100).
    pub pad_arrows: bool,
    pub tap_slop_px: f32,
    pub mouse_slop_px: f32,
    pub long_press_ms: u32,
    pub fling_min_px_s: f32,
    pub wheel_rows_per_notch: i32,
    pub log_input: bool,
    /// The debug synthetic contact source (`touch_debug_input.txt`).
    pub debug_input_file: bool,
    /// Diagnostic: outline every visible hit-testable UI rectangle.
    pub debug_outlines: bool,
    /// Diagnostic: log each touch's UI hit (class, rect, child index).
    pub debug_tap_log: bool,
    /// Diagnostic: log the libafp clip path under each tap (R59; original
    /// libafp only).
    pub afp_inspector: bool,
    /// Shuffle the touch pad's digits per PIN step (E4).
    pub pin_pad_shuffle: bool,
    /// The operator rows "Insert Coin" / "Service Credit" / "Open Test
    /// Menu" (sweep G-P0-1; off unless the operator sets it).
    pub operator_actions: bool,
}

impl TouchSettings {
    /// The design defaults (`smx_enabled` decides `mouse_is_touchscreen`).
    pub fn defaults(smx_enabled: bool) -> Self {
        Self {
            feedback: true,
            cursor: true,
            right_click_back: true,
            mouse_is_touchscreen: smx_enabled,
            lift_grace_ms: 150,
            mouse_lift_grace_ms: 0,
            gameplay_gestures: true,
            gameplay_lane_gestures: false,
            pad_scale: DEFAULT_PAD_SCALE,
            pad_opacity: DEFAULT_PAD_OPACITY,
            pad_arrows: false,
            tap_slop_px: 20.0,
            mouse_slop_px: 8.0,
            long_press_ms: 500,
            fling_min_px_s: 800.0,
            wheel_rows_per_notch: 1,
            log_input: false,
            debug_input_file: false,
            debug_outlines: false,
            debug_tap_log: false,
            afp_inspector: false,
            pin_pad_shuffle: false,
            operator_actions: false,
        }
    }
}

fn get_bool(s: &Map<String, Value>, key: &str, default: bool) -> bool {
    s.get(key).and_then(Value::as_bool).unwrap_or(default)
}

fn get_u32(s: &Map<String, Value>, key: &str, default: u32, lo: u32, hi: u32) -> u32 {
    match s.get(key).and_then(Value::as_i64) {
        Some(v) => v.clamp(lo as i64, hi as i64) as u32,
        None => default,
    }
}

fn get_i32(s: &Map<String, Value>, key: &str, default: i32, lo: i32, hi: i32) -> i32 {
    match s.get(key).and_then(Value::as_i64) {
        Some(v) => v.clamp(i64::from(lo), i64::from(hi)) as i32,
        None => default,
    }
}

fn get_f32(s: &Map<String, Value>, key: &str, default: f32, lo: f32, hi: f32) -> f32 {
    match s.get(key).and_then(Value::as_f64) {
        Some(v) if v.is_finite() => (v as f32).clamp(lo, hi),
        _ => default,
    }
}

/// Read the section (`None` / not an object = all defaults).
pub fn load(section: Option<&Value>, smx_enabled: bool) -> TouchSettings {
    load_migrating(section, smx_enabled, &SmxLegacy::default())
}

/// [`load`], with the retired SMX overlay's values as the defaults of the
/// keys that replaced them (see the module docs).
pub fn load_migrating(
    section: Option<&Value>,
    smx_enabled: bool,
    legacy: &SmxLegacy,
) -> TouchSettings {
    let mut d = TouchSettings::defaults(smx_enabled);
    if let Some(v) = legacy.pad_scale() {
        d.pad_scale = v;
    }
    if let Some(v) = legacy.pad_opacity() {
        d.pad_opacity = v;
    }
    if let Some(v) = legacy.lift_grace_ms() {
        d.lift_grace_ms = v;
    }
    let Some(s) = section.and_then(Value::as_object) else {
        return d;
    };
    TouchSettings {
        feedback: get_bool(s, "feedback", d.feedback),
        cursor: get_bool(s, "cursor", d.cursor),
        right_click_back: get_bool(s, "right_click_back", d.right_click_back),
        mouse_is_touchscreen: get_bool(s, "mouse_is_touchscreen", d.mouse_is_touchscreen),
        lift_grace_ms: get_u32(s, "lift_grace_ms", d.lift_grace_ms, 0, MAX_GRACE_MS),
        mouse_lift_grace_ms: get_u32(
            s,
            "mouse_lift_grace_ms",
            d.mouse_lift_grace_ms,
            0,
            MAX_GRACE_MS,
        ),
        gameplay_gestures: get_bool(s, "gameplay_gestures", d.gameplay_gestures),
        gameplay_lane_gestures: get_bool(s, "gameplay_lane_gestures", d.gameplay_lane_gestures),
        pad_scale: get_i32(
            s,
            "pad_scale",
            d.pad_scale,
            PAD_SCALE_RANGE.0,
            PAD_SCALE_RANGE.1,
        ),
        pad_opacity: get_i32(
            s,
            "pad_opacity",
            d.pad_opacity,
            PAD_OPACITY_RANGE.0,
            PAD_OPACITY_RANGE.1,
        ),
        pad_arrows: get_bool(s, "pad_arrows", d.pad_arrows),
        tap_slop_px: get_f32(s, "tap_slop_px", d.tap_slop_px, 1.0, 200.0),
        mouse_slop_px: get_f32(s, "mouse_slop_px", d.mouse_slop_px, 1.0, 200.0),
        long_press_ms: get_u32(s, "long_press_ms", d.long_press_ms, 100, 5000),
        fling_min_px_s: get_f32(s, "fling_min_px_s", d.fling_min_px_s, 50.0, 20000.0),
        wheel_rows_per_notch: get_u32(
            s,
            "wheel_rows_per_notch",
            d.wheel_rows_per_notch as u32,
            1,
            10,
        ) as i32,
        log_input: get_bool(s, "log_input", d.log_input),
        debug_input_file: get_bool(s, "debug_input_file", d.debug_input_file),
        debug_outlines: get_bool(s, "debug_outlines", d.debug_outlines),
        debug_tap_log: get_bool(s, "debug_tap_log", d.debug_tap_log),
        afp_inspector: get_bool(s, "afp_inspector", d.afp_inspector),
        pin_pad_shuffle: get_bool(s, "pin_pad_shuffle", d.pin_pad_shuffle),
        operator_actions: get_bool(s, "operator_actions", d.operator_actions),
    }
}

/// The touch pad's INSERT CARD ids (`p1card` / `p2card`, 16 hex digits as
/// the SMX section spells them; parsed by the caller): this section's
/// non-empty string, else `fallback` (the `smx_hardware` section's).
pub fn card_ids(section: Option<&Value>, fallback: [Option<String>; 2]) -> [Option<String>; 2] {
    let own = |key: &str| {
        section
            .and_then(Value::as_object)
            .and_then(|s| s.get(key))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .map(str::to_string)
    };
    let [f1, f2] = fallback;
    [own("p1card").or(f1), own("p2card").or(f2)]
}

/// Whether [`load_migrating`] takes an old SMX value for a key this section
/// lacks (the mod then writes the section once, recording it).
pub fn migrates(section: Option<&Value>, legacy: &SmxLegacy) -> bool {
    let absent = |key: &str| {
        section
            .and_then(Value::as_object)
            .map_or(true, |s| !s.contains_key(key))
    };
    (legacy.pad_scale().is_some() && absent("pad_scale"))
        || (legacy.pad_opacity().is_some() && absent("pad_opacity"))
        || (legacy.lift_grace_ms().is_some() && absent("lift_grace_ms"))
}

/// The whole section to write: DLL keys from `live`, every other key of
/// `snapshot` (the section as read at enable) unchanged.
pub fn section_json(live: &TouchSettings, snapshot: Option<&Value>) -> Value {
    let mut out = Map::new();
    if let Some(s) = snapshot.and_then(Value::as_object) {
        for (k, v) in s {
            if !DLL_KEYS.contains(&k.as_str()) {
                out.insert(k.clone(), v.clone());
            }
        }
    }
    out.insert("feedback".into(), Value::Bool(live.feedback));
    out.insert("cursor".into(), Value::Bool(live.cursor));
    out.insert(
        "right_click_back".into(),
        Value::Bool(live.right_click_back),
    );
    out.insert(
        "mouse_is_touchscreen".into(),
        Value::Bool(live.mouse_is_touchscreen),
    );
    out.insert("lift_grace_ms".into(), Value::from(live.lift_grace_ms));
    out.insert(
        "mouse_lift_grace_ms".into(),
        Value::from(live.mouse_lift_grace_ms),
    );
    out.insert(
        "gameplay_gestures".into(),
        Value::Bool(live.gameplay_gestures),
    );
    out.insert(
        "gameplay_lane_gestures".into(),
        Value::Bool(live.gameplay_lane_gestures),
    );
    out.insert("pad_scale".into(), Value::from(live.pad_scale));
    out.insert("pad_opacity".into(), Value::from(live.pad_opacity));
    out.insert("pad_arrows".into(), Value::Bool(live.pad_arrows));
    Value::Object(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn defaults_follow_the_design() {
        let d = load(None, false);
        assert_eq!(d, TouchSettings::defaults(false));
        assert!(d.feedback && d.cursor && d.right_click_back && d.gameplay_gestures);
        assert!(!d.mouse_is_touchscreen && !d.log_input);
        assert!(!d.debug_outlines && !d.debug_tap_log && !d.debug_input_file);
        assert!(!d.afp_inspector && !d.pin_pad_shuffle && !d.pad_arrows);
        assert!(!d.operator_actions, "money actions are opt-in");
        assert!(!d.gameplay_lane_gestures, "lane gestures are opt-in");
        assert_eq!((d.lift_grace_ms, d.mouse_lift_grace_ms), (150, 0));
        assert_eq!((d.tap_slop_px, d.mouse_slop_px), (20.0, 8.0));
        assert_eq!((d.long_press_ms, d.fling_min_px_s), (500, 800.0));
        assert_eq!(d.wheel_rows_per_notch, 1);
        assert_eq!((d.pad_scale, d.pad_opacity), (100, 60));
    }

    #[test]
    fn pad_and_grace_migrate_from_the_smx_overlay() {
        let legacy = SmxLegacy {
            overlay_scale: Some(90),
            overlay_opacity: Some(0.75),
            touch_debounce_ms: Some(200),
        };
        for section in [None, Some(json!({})), Some(json!({ "feedback": false }))] {
            let v = load_migrating(section.as_ref(), true, &legacy);
            assert_eq!((v.pad_scale, v.pad_opacity, v.lift_grace_ms), (90, 75, 200));
            assert!(!v.pad_arrows);
        }
        // Each key of this section wins over its old SMX value.
        let s = json!({ "pad_scale": 120, "pad_opacity": 40, "lift_grace_ms": 0 });
        let v = load_migrating(Some(&s), true, &legacy);
        assert_eq!((v.pad_scale, v.pad_opacity, v.lift_grace_ms), (120, 40, 0));
        // Only the absent ones migrate.
        let s = json!({ "pad_opacity": 100 });
        let v = load_migrating(Some(&s), true, &legacy);
        assert_eq!(
            (v.pad_scale, v.pad_opacity, v.lift_grace_ms),
            (90, 100, 200)
        );
        // Old values are clamped to the new ranges.
        let wild = SmxLegacy {
            overlay_scale: Some(400),
            overlay_opacity: Some(0.01),
            touch_debounce_ms: Some(5000),
        };
        let v = load_migrating(None, false, &wild);
        assert_eq!(
            (v.pad_scale, v.pad_opacity, v.lift_grace_ms),
            (150, 10, MAX_GRACE_MS)
        );
        let nan = SmxLegacy {
            overlay_opacity: Some(f32::NAN),
            ..SmxLegacy::default()
        };
        assert_eq!(load_migrating(None, false, &nan).pad_opacity, 60);
        // No old values: the defaults.
        assert_eq!(
            load_migrating(None, false, &SmxLegacy::default()),
            TouchSettings::defaults(false)
        );
    }

    #[test]
    fn migration_write_only_when_an_old_value_is_taken() {
        let legacy = SmxLegacy {
            overlay_scale: Some(90),
            ..SmxLegacy::default()
        };
        assert!(migrates(None, &legacy));
        assert!(migrates(Some(&json!({ "feedback": true })), &legacy));
        assert!(!migrates(Some(&json!({ "pad_scale": 100 })), &legacy));
        assert!(!migrates(None, &SmxLegacy::default()));
        let grace = SmxLegacy {
            touch_debounce_ms: Some(150),
            ..SmxLegacy::default()
        };
        assert!(migrates(Some(&json!({ "pad_scale": 100 })), &grace));
        assert!(!migrates(Some(&json!({ "lift_grace_ms": 0 })), &grace));
        // A NaN opacity is not a value.
        let nan = SmxLegacy {
            overlay_opacity: Some(f32::NAN),
            ..SmxLegacy::default()
        };
        assert!(!migrates(None, &nan));
    }

    #[test]
    fn pad_keys_are_read_clamped_and_written() {
        let s = json!({ "pad_scale": 10, "pad_opacity": 400, "pad_arrows": true });
        let v = load(Some(&s), false);
        assert_eq!((v.pad_scale, v.pad_opacity), (50, 100));
        assert!(v.pad_arrows);
        let out = section_json(&v, Some(&s));
        assert_eq!(out["pad_scale"], json!(50));
        assert_eq!(out["pad_opacity"], json!(100));
        assert_eq!(out["pad_arrows"], json!(true));
        // A write records the migrated values, so they stop following the
        // SMX section.
        let legacy = SmxLegacy {
            overlay_scale: Some(80),
            overlay_opacity: Some(0.5),
            touch_debounce_ms: Some(250),
        };
        let migrated = load_migrating(None, true, &legacy);
        let out = section_json(&migrated, None);
        assert_eq!(out["pad_scale"], json!(80));
        assert_eq!(out["pad_opacity"], json!(50));
        assert_eq!(out["lift_grace_ms"], json!(250));
        assert_eq!(load(Some(&out), true), migrated);
    }

    #[test]
    fn mouse_is_touchscreen_defaults_on_with_smx() {
        assert!(load(None, true).mouse_is_touchscreen);
        assert!(load(Some(&json!({})), true).mouse_is_touchscreen);
        // An explicit value wins either way.
        let s = json!({ "mouse_is_touchscreen": false });
        assert!(!load(Some(&s), true).mouse_is_touchscreen);
        let s = json!({ "mouse_is_touchscreen": true });
        assert!(load(Some(&s), false).mouse_is_touchscreen);
    }

    #[test]
    fn values_are_read_and_clamped() {
        let s = json!({
            "feedback": false, "cursor": false, "right_click_back": false,
            "lift_grace_ms": 5000, "mouse_lift_grace_ms": -3,
            "gameplay_gestures": false, "tap_slop_px": 30, "mouse_slop_px": 0.0,
            "long_press_ms": 10, "fling_min_px_s": 1e9, "wheel_rows_per_notch": 3,
            "log_input": true, "debug_input_file": true,
            "debug_outlines": true, "debug_tap_log": true, "afp_inspector": true,
        });
        let v = load(Some(&s), false);
        assert!(!v.feedback && !v.cursor && !v.right_click_back && !v.gameplay_gestures);
        assert_eq!((v.lift_grace_ms, v.mouse_lift_grace_ms), (MAX_GRACE_MS, 0));
        assert_eq!((v.tap_slop_px, v.mouse_slop_px), (30.0, 1.0));
        assert_eq!((v.long_press_ms, v.fling_min_px_s), (100, 20000.0));
        assert_eq!(v.wheel_rows_per_notch, 3);
        assert!(v.log_input && v.debug_input_file);
        assert!(v.debug_outlines && v.debug_tap_log && v.afp_inspector);
        assert!(!v.pin_pad_shuffle && !v.pad_arrows);
        let s = json!({
            "pin_pad_shuffle": true, "pad_arrows": true, "gameplay_lane_gestures": true,
            "operator_actions": true,
        });
        let v = load(Some(&s), false);
        assert!(v.pin_pad_shuffle && v.pad_arrows && v.gameplay_lane_gestures);
        assert!(v.operator_actions);
    }

    #[test]
    fn card_ids_prefer_this_section() {
        let fb = [Some("AAAA".to_string()), Some("BBBB".to_string())];
        assert_eq!(card_ids(None, fb.clone()), fb);
        let s = json!({ "p1card": " E004010000000001 ", "p2card": "" });
        assert_eq!(
            card_ids(Some(&s), fb.clone()),
            [
                Some("E004010000000001".to_string()),
                Some("BBBB".to_string())
            ]
        );
        let s = json!({ "p2card": "E004010000000002" });
        assert_eq!(
            card_ids(Some(&s), [None, None]),
            [None, Some("E004010000000002".to_string())]
        );
        let s = json!({ "p1card": 12 });
        assert_eq!(card_ids(Some(&s), [None, None]), [None, None]);
    }

    #[test]
    fn wrong_types_fall_back_to_defaults() {
        let s = json!({ "feedback": "yes", "lift_grace_ms": "200", "tap_slop_px": null });
        assert_eq!(load(Some(&s), false), TouchSettings::defaults(false));
        assert_eq!(
            load(Some(&json!([1, 2])), false),
            TouchSettings::defaults(false)
        );
    }

    #[test]
    fn write_emits_every_dll_key() {
        let live = TouchSettings {
            lift_grace_ms: 250,
            ..TouchSettings::defaults(true)
        };
        let out = section_json(&live, None);
        let obj = out.as_object().expect("object");
        for k in DLL_KEYS {
            assert!(obj.contains_key(k), "{k}");
        }
        assert_eq!(obj.len(), DLL_KEYS.len());
        assert_eq!(out["lift_grace_ms"], json!(250));
        assert_eq!(out["mouse_is_touchscreen"], json!(true));
        assert_eq!(out["gameplay_lane_gestures"], json!(false));
    }

    #[test]
    fn operator_keys_survive_a_rewrite() {
        let snapshot = json!({
            "tap_slop_px": 30, "log_input": true, "wheel_rows_per_notch": 2,
            "afp_inspector": true, "pin_pad_shuffle": true, "feedback": true, "lift_grace_ms": 150,
            "p1card": "E004010000000001", "pad_arrows": true, "future_key": 3,
            "debug_input_file": true, "debug_outlines": true, "debug_tap_log": false,
            "operator_actions": true,
        });
        let mut live = load(Some(&snapshot), false);
        live.feedback = false;
        live.lift_grace_ms = 300;
        let out = section_json(&live, Some(&snapshot));
        assert_eq!(out["tap_slop_px"], json!(30));
        assert_eq!(out["log_input"], json!(true));
        assert_eq!(out["debug_input_file"], json!(true));
        assert_eq!(out["debug_outlines"], json!(true));
        assert_eq!(out["debug_tap_log"], json!(false));
        assert_eq!(out["wheel_rows_per_notch"], json!(2));
        assert_eq!(out["afp_inspector"], json!(true));
        // The pad's operator keys and a key a later version adds are carried.
        assert_eq!(out["pin_pad_shuffle"], json!(true));
        assert_eq!(out["pad_arrows"], json!(true));
        assert_eq!(out["p1card"], json!("E004010000000001"));
        assert_eq!(out["operator_actions"], json!(true));
        assert_eq!(out["future_key"], json!(3));
        assert!(out.get("p2card").is_none());
        // DLL keys come from the live state.
        assert_eq!(out["feedback"], json!(false));
        assert_eq!(out["lift_grace_ms"], json!(300));
        // Operator keys missing from the snapshot are never written.
        assert!(out.get("mouse_slop_px").is_none());
        assert!(out.get("long_press_ms").is_none());
        // The money key is never written by the DLL.
        assert!(section_json(&live, None).get("operator_actions").is_none());
        // Re-reading what was written gives the live settings back.
        assert_eq!(load(Some(&out), false), live);
    }
}
