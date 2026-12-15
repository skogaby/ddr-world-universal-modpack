//! Lane cover by finger — the pure half of `services::lane_cover` (touch
//! R94; research `.agents/scratchpad/2026-12-14-touchscreen-research/
//! H_tabs_and_lane_cover.md` §B).
//!
//! The cover value lives in the player's option (percent of the cover
//! layer's height `h`: 0..100, or 0..50 for both covers together) and
//! `CoverActor::place_layers` puts the covers' inner edges at canvas y
//! `h·p/100` (top cover) and `h − h·p/100` (bottom cover). The actor's
//! kind says which cover its message moves:
//!
//! | kind | cover | value range |
//! |---|---|---|
//! | 0 | top (Hidden+, or Sudden+ in reverse) | 0..100 |
//! | 1 | bottom (Sudden+, or Hidden+ in reverse) | 0..100 |
//! | 2 | both (Hidden+Sudden+) | 0..50 |
//!
//! - [`target_percent`]: the value that puts the moving edge under finger
//!   y — kind 2 drags whichever edge is nearer (the covers move together).
//! - [`messages`]: the two `0x1041` deltas that land exactly on a value
//!   without reading the current one: the handler clamps, so a large step
//!   toward 0 first, then the value itself; the handler negates the delta
//!   for kind 1, so its deltas are mirrored.
//!
//! Pure and `crate::`-free (`scripts/validate_touch_controls.sh`).

/// The layer height used when the live one is unreadable (the 720 px
/// stage).
pub const DEFAULT_HEIGHT: f64 = 720.0;
/// More than any value: one step of this clamps to 0.
pub const CLAMP_STEP: i32 = 1000;

/// Which cover a `CoverActor` moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Top,
    Bottom,
    Both,
}

impl Kind {
    pub fn from_raw(raw: i32) -> Option<Kind> {
        match raw {
            0 => Some(Kind::Top),
            1 => Some(Kind::Bottom),
            2 => Some(Kind::Both),
            _ => None,
        }
    }

    /// The handler's clamp.
    pub fn max(self) -> i32 {
        match self {
            Kind::Both => 50,
            Kind::Top | Kind::Bottom => 100,
        }
    }
}

/// The layer height to map with: the live one when plausible, else
/// [`DEFAULT_HEIGHT`].
pub fn height(live: Option<i32>) -> f64 {
    match live {
        Some(h) if (64..=4096).contains(&h) => f64::from(h),
        _ => DEFAULT_HEIGHT,
    }
}

/// The value that puts `kind`'s moving edge at canvas `y` (layer height
/// `h`), clamped like the handler.
pub fn target_percent(kind: Kind, y: f64, h: f64) -> Option<i32> {
    if !y.is_finite() || !h.is_finite() || h <= 0.0 {
        return None;
    }
    let y = y.clamp(0.0, h);
    let from_edge = match kind {
        Kind::Top => y,
        Kind::Bottom => h - y,
        Kind::Both => y.min(h - y),
    };
    let p = (100.0 * from_edge / h).round() as i32;
    Some(p.clamp(0, kind.max()))
}

/// The `0x1041` data values that move `kind`'s value to `target`: first
/// to 0 (clamped), then to `target` (the handler negates kind 1's).
pub fn messages(kind: Kind, target: i32) -> [i32; 2] {
    let target = target.clamp(0, kind.max());
    match kind {
        Kind::Bottom => [CLAMP_STEP, -target],
        Kind::Top | Kind::Both => [-CLAMP_STEP, target],
    }
}

/// What the handler does with `data` from `cur` (its clamp and kind-1
/// negation) — the model [`messages`] is checked against.
pub fn apply(kind: Kind, cur: i32, data: i32) -> i32 {
    let delta = if kind == Kind::Bottom { -data } else { data };
    cur.saturating_add(delta).clamp(0, kind.max())
}

/// The inner edge's canvas y for `kind` at value `p` (layer height `h`) —
/// the game's placement (for kind 2, the top cover's edge).
pub fn edge_y(kind: Kind, p: i32, h: f64) -> f64 {
    let off = h * f64::from(p) / 100.0;
    match kind {
        Kind::Top | Kind::Both => off,
        Kind::Bottom => h - off,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const H: f64 = 720.0;

    #[test]
    fn kinds_and_ranges() {
        assert_eq!(Kind::from_raw(0), Some(Kind::Top));
        assert_eq!(Kind::from_raw(1), Some(Kind::Bottom));
        assert_eq!(Kind::from_raw(2), Some(Kind::Both));
        assert_eq!(Kind::from_raw(3), None);
        assert_eq!(Kind::from_raw(-1), None);
        assert_eq!(
            (Kind::Top.max(), Kind::Bottom.max(), Kind::Both.max()),
            (100, 100, 50)
        );
    }

    #[test]
    fn height_falls_back_to_the_stage() {
        assert_eq!(height(Some(720)), 720.0);
        assert_eq!(height(Some(1080)), 1080.0);
        for bad in [None, Some(0), Some(-5), Some(10), Some(100_000)] {
            assert_eq!(height(bad), DEFAULT_HEIGHT, "{bad:?}");
        }
    }

    #[test]
    fn top_cover_edge_follows_the_finger() {
        assert_eq!(target_percent(Kind::Top, 0.0, H), Some(0));
        assert_eq!(target_percent(Kind::Top, 72.0, H), Some(10));
        assert_eq!(target_percent(Kind::Top, 360.0, H), Some(50));
        assert_eq!(target_percent(Kind::Top, 720.0, H), Some(100));
        // Off the canvas: clamped.
        assert_eq!(target_percent(Kind::Top, -40.0, H), Some(0));
        assert_eq!(target_percent(Kind::Top, 900.0, H), Some(100));
        // Rounded to the nearest unit (7.2 px each).
        assert_eq!(target_percent(Kind::Top, 75.0, H), Some(10));
        assert_eq!(target_percent(Kind::Top, 76.0, H), Some(11));
    }

    #[test]
    fn bottom_cover_edge_follows_the_finger() {
        assert_eq!(target_percent(Kind::Bottom, 720.0, H), Some(0));
        assert_eq!(target_percent(Kind::Bottom, 648.0, H), Some(10));
        assert_eq!(target_percent(Kind::Bottom, 360.0, H), Some(50));
        assert_eq!(target_percent(Kind::Bottom, 0.0, H), Some(100));
    }

    #[test]
    fn both_covers_take_the_nearer_edge() {
        // Upper half: the top cover's edge; lower half: the bottom's.
        assert_eq!(target_percent(Kind::Both, 72.0, H), Some(10));
        assert_eq!(target_percent(Kind::Both, 648.0, H), Some(10));
        assert_eq!(target_percent(Kind::Both, 216.0, H), Some(30));
        assert_eq!(target_percent(Kind::Both, 504.0, H), Some(30));
        // The middle closes both; never past 50.
        assert_eq!(target_percent(Kind::Both, 360.0, H), Some(50));
        assert_eq!(target_percent(Kind::Both, 0.0, H), Some(0));
        assert_eq!(target_percent(Kind::Both, 720.0, H), Some(0));
    }

    #[test]
    fn target_round_trips_through_the_edge() {
        for kind in [Kind::Top, Kind::Bottom] {
            for p in 0..=100 {
                let y = edge_y(kind, p, H);
                assert_eq!(target_percent(kind, y, H), Some(p), "{kind:?} {p}");
            }
        }
        for p in 0..=50 {
            assert_eq!(
                target_percent(Kind::Both, edge_y(Kind::Both, p, H), H),
                Some(p)
            );
            assert_eq!(
                target_percent(Kind::Both, H - edge_y(Kind::Both, p, H), H),
                Some(p),
                "the bottom edge of both covers"
            );
        }
        // Another layer height maps the same way.
        assert_eq!(target_percent(Kind::Top, 540.0, 1080.0), Some(50));
    }

    #[test]
    fn bad_inputs_map_to_nothing() {
        assert_eq!(target_percent(Kind::Top, f64::NAN, H), None);
        assert_eq!(target_percent(Kind::Top, 10.0, 0.0), None);
        assert_eq!(target_percent(Kind::Top, 10.0, f64::INFINITY), None);
    }

    #[test]
    fn two_messages_land_on_the_target_from_anywhere() {
        for kind in [Kind::Top, Kind::Bottom, Kind::Both] {
            for cur in [0, 1, 10, 37, kind.max()] {
                for target in [0, 1, 10, 42, kind.max(), kind.max() + 20, -3] {
                    let [a, b] = messages(kind, target);
                    let v = apply(kind, apply(kind, cur, a), b);
                    assert_eq!(v, target.clamp(0, kind.max()), "{kind:?} {cur} -> {target}");
                }
            }
        }
        // Kind 1's deltas are mirrored (the handler negates them).
        assert_eq!(messages(Kind::Bottom, 30), [1000, -30]);
        assert_eq!(messages(Kind::Top, 30), [-1000, 30]);
        assert_eq!(messages(Kind::Both, 70), [-1000, 50]);
    }

    #[test]
    fn handler_model_matches_the_stock_buttons() {
        // UP sends -1, DOWN +1: UP shortens the top cover, grows the bottom.
        assert_eq!(apply(Kind::Top, 10, -1), 9);
        assert_eq!(apply(Kind::Bottom, 10, -1), 11);
        assert_eq!(apply(Kind::Both, 50, 1), 50);
        assert_eq!(apply(Kind::Top, 0, -1), 0);
    }
}
