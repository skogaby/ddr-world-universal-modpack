//! The state behind the touch feedback visuals (design R37, R38, §4.3
//! feedback.rs): the ripple pool, the press-highlight hold, the software
//! cursor's visibility and the scene gate shared by all of them. The
//! drawing is `feedback.rs`.
//!
//! - **Ripples** — at most [`MAX_RIPPLES`] live (a new one replaces the
//!   oldest), each [`RIPPLE_MS`]: the radius eases out from 0 to
//!   [`RIPPLE_RADIUS`] canvas px while the alpha falls from 1 to 0.
//! - **Press highlight** — the source (the active controller, or the mod
//!   menu) reports the pressed element's rectangle every event and frame;
//!   it shows at once and stays while reported, and in all at least
//!   [`HIGHLIGHT_MIN_MS`] so a quick tap still flashes.
//! - **Cursor** — shown while the latest input of any kind was a mouse that
//!   is not a touchscreen, fully for [`CURSOR_IDLE_MS`] after it last moved,
//!   then faded out over [`CURSOR_FADE_MS`]; hidden at once by touch / pen.
//! - **Gate** — nothing draws before the first scene, in gameplay, or in
//!   e-amusement entry (R41: no hint of where the PIN screen was touched).
//!
//! Pure and `crate::`-free (`scripts/validate_touch_controls.sh`); the scene
//! literals are pinned against `types::scenes` in `feedback.rs`.

/// Canonical GAMEPLAY.
pub const GAMEPLAY: i32 = 28;
/// Canonical e-amusement entry (the PIN is typed here).
pub const EAM_ENTRY: i32 = 19;

pub const MAX_RIPPLES: usize = 8;
pub const RIPPLE_MS: u64 = 250;
/// Final ripple radius (canvas px).
pub const RIPPLE_RADIUS: f32 = 48.0;
/// Shortest press-highlight flash.
pub const HIGHLIGHT_MIN_MS: u64 = 150;
pub const CURSOR_IDLE_MS: u64 = 3000;
pub const CURSOR_FADE_MS: u64 = 250;

/// Canvas rectangle `(x0, y0, x1, y1)`.
pub type Rect = (f32, f32, f32, f32);

/// Whether any feedback visual may draw in `scene`.
pub fn visuals_allowed(scene: i32) -> bool {
    scene >= 0 && scene != GAMEPLAY && scene != EAM_ENTRY
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Ripple {
    x: f32,
    y: f32,
    born_ms: u64,
}

/// One ripple as drawn now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RippleFrame {
    pub x: f32,
    pub y: f32,
    pub radius: f32,
    /// 0..=1.
    pub alpha: f32,
}

/// Radius and alpha at age `age_ms` (`None` once expired).
pub fn ripple_curve(age_ms: u64) -> Option<(f32, f32)> {
    if age_ms >= RIPPLE_MS {
        return None;
    }
    let t = age_ms as f32 / RIPPLE_MS as f32;
    let inv = 1.0 - t;
    let radius = RIPPLE_RADIUS * (1.0 - inv * inv * inv);
    Some((radius, inv * inv))
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Ripples {
    slots: [Option<Ripple>; MAX_RIPPLES],
}

impl Ripples {
    pub fn new() -> Self {
        Self::default()
    }

    /// A ripple at `(x, y)` from `now`; replaces an expired slot, else the
    /// oldest.
    pub fn spawn(&mut self, x: f32, y: f32, now: u64) {
        let r = Ripple { x, y, born_ms: now };
        let free = self.slots.iter().position(|s| match s {
            None => true,
            Some(s) => now.saturating_sub(s.born_ms) >= RIPPLE_MS,
        });
        let at = free.unwrap_or_else(|| {
            self.slots
                .iter()
                .enumerate()
                .min_by_key(|(_, s)| s.map_or(0, |s| s.born_ms))
                .map_or(0, |(i, _)| i)
        });
        if let Some(slot) = self.slots.get_mut(at) {
            *slot = Some(r);
        }
    }

    /// The ripples alive at `now`, oldest first.
    pub fn live(&self, now: u64) -> Vec<RippleFrame> {
        let mut v: Vec<(u64, RippleFrame)> = self
            .slots
            .iter()
            .flatten()
            .filter_map(|r| {
                let (radius, alpha) = ripple_curve(now.saturating_sub(r.born_ms))?;
                Some((
                    r.born_ms,
                    RippleFrame {
                        x: r.x,
                        y: r.y,
                        radius,
                        alpha,
                    },
                ))
            })
            .collect();
        v.sort_by_key(|(t, _)| *t);
        v.into_iter().map(|(_, f)| f).collect()
    }

    pub fn is_idle(&self, now: u64) -> bool {
        self.live(now).is_empty()
    }

    pub fn clear(&mut self) {
        self.slots = [None; MAX_RIPPLES];
    }
}

/// The press highlight's hold.
#[derive(Clone, Copy, Debug, Default)]
pub struct Highlight {
    rect: Option<Rect>,
    since_ms: u64,
    /// The source still reports the rect.
    held: bool,
}

impl Highlight {
    pub fn new() -> Self {
        Self::default()
    }

    /// The source's pressed rectangle now (`None` = nothing pressed).
    pub fn update(&mut self, rect: Option<Rect>, now: u64) {
        match rect {
            Some(r) => {
                if !self.held || self.rect != Some(r) {
                    self.since_ms = now;
                }
                self.rect = Some(r);
                self.held = true;
            }
            None => self.held = false,
        }
    }

    /// The rectangle to draw at `now`.
    pub fn shown(&self, now: u64) -> Option<Rect> {
        let r = self.rect?;
        (self.held || now.saturating_sub(self.since_ms) < HIGHLIGHT_MIN_MS).then_some(r)
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }
}

/// The software cursor's alpha (0..=1): `enabled` = the Mouse Cursor row,
/// `latest_is_mouse` = the most recent input of any kind was the mouse,
/// `idle_ms` = since it last moved or clicked.
pub fn cursor_alpha(
    enabled: bool,
    latest_is_mouse: bool,
    mouse_is_touchscreen: bool,
    idle_ms: u64,
) -> f32 {
    if !enabled || !latest_is_mouse || mouse_is_touchscreen {
        return 0.0;
    }
    if idle_ms < CURSOR_IDLE_MS {
        return 1.0;
    }
    let fade = idle_ms - CURSOR_IDLE_MS;
    if fade >= CURSOR_FADE_MS {
        0.0
    } else {
        1.0 - fade as f32 / CURSOR_FADE_MS as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ripple_curve_grows_and_fades() {
        let (r0, a0) = ripple_curve(0).expect("live");
        assert_eq!((r0, a0), (0.0, 1.0));
        let (rm, am) = ripple_curve(125).expect("live");
        assert!(rm > RIPPLE_RADIUS / 2.0 && rm < RIPPLE_RADIUS, "{rm}");
        assert!(am > 0.0 && am < 1.0, "{am}");
        let (re, ae) = ripple_curve(249).expect("live");
        assert!((re - RIPPLE_RADIUS).abs() < 0.1, "{re}");
        assert!(ae < 0.01 && ae < am);
        assert_eq!(ripple_curve(250), None);
        // Monotonic.
        let mut last = (-1.0, 2.0);
        for t in 0..RIPPLE_MS {
            let (r, a) = ripple_curve(t).expect("live");
            assert!(r >= last.0 && a <= last.1, "t={t}");
            last = (r, a);
        }
    }

    #[test]
    fn ripples_expire_and_order() {
        let mut p = Ripples::new();
        p.spawn(10.0, 20.0, 1000);
        p.spawn(30.0, 40.0, 1100);
        let live = p.live(1200);
        assert_eq!(live.len(), 2);
        assert_eq!((live[0].x, live[0].y), (10.0, 20.0));
        assert_eq!(p.live(1250).len(), 1);
        assert!(p.is_idle(1350));
        p.spawn(1.0, 1.0, 2000);
        p.clear();
        assert!(p.is_idle(2000));
    }

    #[test]
    fn ripple_pool_is_capped() {
        let mut p = Ripples::new();
        for i in 0..9u64 {
            p.spawn(i as f32, 0.0, 100 + i);
        }
        let live = p.live(110);
        assert_eq!(live.len(), MAX_RIPPLES);
        assert!(
            live.iter().all(|r| r.x != 0.0),
            "the first one was replaced"
        );
        assert_eq!(live.last().map(|r| r.x), Some(8.0));
        // An expired slot is reused before a live one.
        let mut p = Ripples::new();
        for i in 0..8u64 {
            p.spawn(i as f32, 0.0, i * 100);
        }
        p.spawn(99.0, 0.0, 760); // slots born 0..=500 expired
        assert_eq!(p.live(760).len(), 3);
    }

    #[test]
    fn quick_tap_flashes_for_the_minimum() {
        let r = (1.0, 2.0, 3.0, 4.0);
        let mut h = Highlight::new();
        assert_eq!(h.shown(0), None);
        h.update(Some(r), 0);
        assert_eq!(h.shown(0), Some(r));
        h.update(None, 40);
        assert_eq!(h.shown(100), Some(r));
        assert_eq!(h.shown(149), Some(r));
        assert_eq!(h.shown(150), None);
    }

    #[test]
    fn long_press_holds_until_released() {
        let r = (1.0, 2.0, 3.0, 4.0);
        let mut h = Highlight::new();
        for t in (0..=600).step_by(16) {
            h.update(Some(r), t);
            assert_eq!(h.shown(t), Some(r));
        }
        h.update(None, 610);
        assert_eq!(h.shown(610), None);
    }

    #[test]
    fn a_new_press_replaces_and_restarts() {
        let a = (1.0, 1.0, 2.0, 2.0);
        let b = (5.0, 5.0, 6.0, 6.0);
        let mut h = Highlight::new();
        h.update(Some(a), 0);
        h.update(Some(b), 50);
        assert_eq!(h.shown(50), Some(b));
        h.update(None, 60);
        assert_eq!(h.shown(190), Some(b));
        assert_eq!(h.shown(200), None);
        // The same rect pressed again after a release restarts the hold.
        h.update(Some(b), 1000);
        h.update(None, 1010);
        assert_eq!(h.shown(1100), Some(b));
        h.clear();
        assert_eq!(h.shown(1100), None);
    }

    #[test]
    fn cursor_visibility_table() {
        assert_eq!(cursor_alpha(true, true, false, 0), 1.0);
        assert_eq!(cursor_alpha(true, true, false, 2999), 1.0);
        let mid = cursor_alpha(true, true, false, 3125);
        assert!(mid > 0.0 && mid < 1.0, "{mid}");
        assert_eq!(cursor_alpha(true, true, false, 3250), 0.0);
        assert_eq!(cursor_alpha(true, true, false, 99_999), 0.0);
        // Touch / pen was the latest input.
        assert_eq!(cursor_alpha(true, false, false, 0), 0.0);
        // The mouse is a touch frame.
        assert_eq!(cursor_alpha(true, true, true, 0), 0.0);
        // The row is off.
        assert_eq!(cursor_alpha(false, true, false, 0), 0.0);
    }

    #[test]
    fn scene_gate() {
        assert!(!visuals_allowed(-1));
        assert!(!visuals_allowed(GAMEPLAY));
        assert!(!visuals_allowed(EAM_ENTRY));
        for s in [7, 14, 20, 25, 30, 32, 42] {
            assert!(visuals_allowed(s), "{s}");
        }
    }
}
