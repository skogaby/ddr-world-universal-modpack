//! Pixel-follow drag planning (design R54, D33; the folder carousel by
//! D32) — the part of `pixel_drag.rs` that needs no game memory.
//!
//! The game scrolls a `GridPanel` by easing an offset toward "current
//! item at its rest place" every frame (`follow_target_offset`: `t =
//! target − cur.pos` on the grid's axis, `offset += (t − offset)·rate`,
//! `children.pos += offset`). With the rate held at 0 the offset *is* the
//! content position, and every item's place is its layout place plus the
//! offset whichever item is current (the ring wrap is compensated by the
//! game's own `update_selection`). So the drag adds the finger's travel on
//! the axis to the offset, and this file decides the rest from the
//! current item's **displacement** `d` from its rest place (`cur.pos −
//! target` on the axis, read live each frame; + = content moved down /
//! right):
//!
//! - [`neighbours`]: the adjacent item in each direction and its pitch —
//!   `wheel_math::plan_step` on the axis ([`Axis::X`] transposes the
//!   rectangles, so a horizontal carousel's columns are planned as rows).
//! - [`crossing`]: past half a pitch the selection moves one item, so the
//!   selection (and its preview / info panel) follows the content; the
//!   displacement then re-bases by that pitch ([`rebase`]) — the content
//!   itself does not move.
//! - [`resist`]: past the end of a non-wrapping list the content follows
//!   the finger at half rate, at most [`MAX_OVERSCROLL_PX`].
//! - [`Momentum`]: a flick coasts with time-based friction — an
//!   exponential ease-out that starts at the release speed and travels as
//!   far as Step 6's row-stepped fling did ([`fling_distance`]: 1 +
//!   log₁.₂₅(v / fling_min) items, the feel the maintainer approved), the
//!   distance snapped so it ends on an item.
//! - [`Follow`]: the per-grid state machine the controller ticks once per
//!   frame: drag → (coast) → done; on done the controller restores the
//!   game's rate and its easing settles the current item.
//!
//! Pure and `crate::`-free; mounted by `scripts/validate_touch_controls.sh`.

use super::wheel_math::{self, RowItem, RowStep, EARLIER, LATER};

/// A canvas rectangle `(x0, y0, x1, y1)`.
pub type Area = (f64, f64, f64, f64);

/// Farthest the content follows past the end of a non-wrapping list.
pub const MAX_OVERSCROLL_PX: f64 = 120.0;
/// Drag rate past the end (at the end; falls to 0 at the bound).
pub const OVERSCROLL_RATE: f64 = 0.5;
/// Momentum time constant bounds.
pub const TAU_MIN_MS: f64 = 80.0;
pub const TAU_MAX_MS: f64 = 900.0;
/// A coast hands over to the game's easing once it is slower than this
/// (the exponential tail would otherwise creep for seconds); the easing
/// settles the few px left on the item the coast was aimed at.
pub const COAST_STOP_SPEED: f64 = 30.0;
/// ... or after this many time constants.
pub const COAST_MAX_TAUS: f64 = 5.0;
/// Growth per row of Step 6's fling (`wheel_math::FLING_GROWTH`).
const ROW_FLING_GROWTH: f64 = wheel_math::FLING_GROWTH;

/// The grid's scroll axis.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    /// Horizontal (the folder carousel).
    X,
    /// Vertical (the song wheel).
    Y,
}

impl Axis {
    /// The axis component of `(x, y)`.
    pub fn of(self, (x, y): (f64, f64)) -> f64 {
        match self {
            Axis::X => x,
            Axis::Y => y,
        }
    }
}

/// `r` with x and y swapped.
pub fn transpose(r: Area) -> Area {
    (r.1, r.0, r.3, r.2)
}

/// `items` as `plan_step` sees them for `axis` (rows along the axis).
pub fn along(items: &[RowItem], axis: Axis) -> Vec<RowItem> {
    items
        .iter()
        .map(|i| RowItem {
            rect: match axis {
                Axis::Y => i.rect,
                Axis::X => transpose(i.rect),
            },
            ..*i
        })
        .collect()
}

/// The current item's adjacent items on the axis.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Neighbours {
    /// Above / left.
    pub earlier: Option<RowStep>,
    /// Below / right.
    pub later: Option<RowStep>,
}

impl Neighbours {
    pub fn get(&self, dir: i32) -> Option<RowStep> {
        if dir > 0 {
            self.later
        } else {
            self.earlier
        }
    }
}

/// The adjacent selectable items of `current` on `axis`.
pub fn neighbours(items: &[RowItem], current: usize, axis: Axis) -> Neighbours {
    let v = along(items, axis);
    Neighbours {
        earlier: wheel_math::plan_step(&v, current, EARLIER),
        later: wheel_math::plan_step(&v, current, LATER),
    }
}

/// The selection step displacement `d` asks for: later once the next item
/// is closer to the rest place than the current one (`d < −pitch/2`),
/// earlier likewise.
pub fn crossing(d: f64, n: &Neighbours) -> Option<i32> {
    if !d.is_finite() {
        return None;
    }
    if let Some(l) = n.later {
        if d < -l.pitch / 2.0 {
            return Some(LATER);
        }
    }
    if let Some(e) = n.earlier {
        if d > e.pitch / 2.0 {
            return Some(EARLIER);
        }
    }
    None
}

/// The displacement after the selection stepped `dir` over `pitch` (the
/// new current item's rest place is one pitch further).
pub fn rebase(d: f64, dir: i32, pitch: f64) -> f64 {
    d + f64::from(dir.signum()) * pitch
}

/// The part of a content move `delta` (from displacement `d`) to apply:
/// past an end with no neighbour, moving further out is damped and
/// bounded; moving back is not.
pub fn resist(d: f64, delta: f64, n: &Neighbours) -> f64 {
    if !d.is_finite() || !delta.is_finite() {
        return 0.0;
    }
    // Content moving up / left with nothing later, or down / right with
    // nothing earlier, past the rest place.
    let outward = (delta < 0.0 && n.later.is_none()) || (delta > 0.0 && n.earlier.is_none());
    if !outward {
        return delta;
    }
    let sign = delta.signum();
    // Overscroll before the move (≥ 0), and the free part up to the rest.
    let over = (d * sign).max(0.0);
    let free = (-d * sign).max(0.0).min(delta.abs());
    let rest = delta.abs() - free;
    let room = (MAX_OVERSCROLL_PX - over).max(0.0);
    let damped = (rest * OVERSCROLL_RATE * (room / MAX_OVERSCROLL_PX)).min(room);
    sign * (free + damped)
}

/// How far Step 6's row-stepped fling travelled for a release at `speed`
/// px/s: 1 + log₁.₂₅(speed / fling_min) items of `pitch` (continuous), 0
/// below `fling_min`, at most [`wheel_math::FLING_MAX_STEPS`] items.
pub fn fling_distance(speed: f64, fling_min: f64, pitch: f64) -> f64 {
    let speed = speed.abs();
    let min = fling_min.max(1.0);
    if !speed.is_finite() || !min.is_finite() || !pitch.is_finite() || speed < min {
        return 0.0;
    }
    let items = (1.0 + (speed / min).ln() / ROW_FLING_GROWTH.ln())
        .min(f64::from(wheel_math::FLING_MAX_STEPS));
    items * pitch.max(wheel_math::MIN_PITCH_PX)
}

/// A flick's coast: `S·(1 − e^{−t/τ})`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Momentum {
    /// Signed total travel.
    total: f64,
    tau_ms: f64,
    start_ms: u64,
    travelled: f64,
}

impl Momentum {
    /// A coast for a release at velocity `v` (px/s on the axis, + = down /
    /// right) from displacement `d0`, or `None` below `fling_min`. `pitch`
    /// (the item pitch in the coast's direction) snaps the end onto an
    /// item; a non-finite / tiny pitch leaves it unsnapped.
    pub fn start(v: f64, fling_min: f64, pitch: f64, d0: f64, now_ms: u64) -> Option<Self> {
        if !v.is_finite() || !d0.is_finite() {
            return None;
        }
        let raw = fling_distance(v, fling_min, pitch) * v.signum();
        if raw == 0.0 {
            return None;
        }
        let mut total = raw;
        if pitch.is_finite() && pitch >= wheel_math::MIN_PITCH_PX {
            let snapped = ((d0 + raw) / pitch).round() * pitch - d0;
            if snapped * v.signum() > 0.0 {
                total = snapped;
            }
        }
        let tau_ms = (total.abs() / v.abs() * 1000.0).clamp(TAU_MIN_MS, TAU_MAX_MS);
        Some(Self {
            total,
            tau_ms,
            start_ms: now_ms,
            travelled: 0.0,
        })
    }

    pub fn total(&self) -> f64 {
        self.total
    }

    pub fn tau_ms(&self) -> f64 {
        self.tau_ms
    }

    /// The speed at the start (px/s).
    pub fn initial_speed(&self) -> f64 {
        self.total / self.tau_ms * 1000.0
    }

    /// The travel since the last call, and whether the coast is over
    /// (slower than [`COAST_STOP_SPEED`]: the rest — at most that speed ×
    /// τ — is left to the game's easing).
    pub fn advance(&mut self, now_ms: u64) -> (f64, bool) {
        let t = now_ms.saturating_sub(self.start_ms) as f64;
        let pos = self.total * (1.0 - (-t / self.tau_ms).exp());
        let speed = (self.total - pos).abs() / self.tau_ms * 1000.0;
        let done = speed < COAST_STOP_SPEED || t >= COAST_MAX_TAUS * self.tau_ms;
        let delta = pos - self.travelled;
        self.travelled = pos;
        (delta, done)
    }
}

/// What one frame of a [`Follow`] asks the controller to do.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FollowStep {
    /// Add to the grid offset (axis).
    pub delta: f64,
    /// Move the selection one item (`LATER` / `EARLIER`).
    pub select: Option<i32>,
    /// The follow is over: restore the game's rate (after this frame's
    /// delta and selection).
    pub done: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    Idle,
    Drag {
        pending: f64,
    },
    /// Released without a coast: the drag's last travel, then done.
    Settle {
        pending: f64,
    },
    Coast(Momentum),
}

/// One grid's pixel-follow: drag, optional coast, done.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Follow {
    phase: Phase,
}

impl Default for Follow {
    fn default() -> Self {
        Self::new()
    }
}

impl Follow {
    pub const fn new() -> Self {
        Self { phase: Phase::Idle }
    }

    /// A drag began (the controller holds the grid's rate at 0).
    pub fn begin(&mut self) {
        self.phase = Phase::Drag { pending: 0.0 };
    }

    /// The finger moved `delta` px on the axis.
    pub fn drag(&mut self, delta: f64) {
        if let Phase::Drag { pending } = &mut self.phase {
            if delta.is_finite() {
                *pending =
                    (*pending + delta).clamp(-wheel_math::MAX_TRAVEL_PX, wheel_math::MAX_TRAVEL_PX);
            }
        }
    }

    /// The finger lifted with velocity `v` (px/s on the axis) at
    /// displacement `d`: coast when fast enough (`n` gives the snap pitch
    /// in the coast's direction), else done at the next tick.
    pub fn release(&mut self, v: f64, fling_min: f64, d: f64, n: &Neighbours, now_ms: u64) {
        let Phase::Drag { pending } = self.phase else {
            return;
        };
        let d = d + pending;
        let dir = if v > 0.0 { EARLIER } else { LATER };
        let pitch = n
            .get(dir)
            .or_else(|| n.get(-dir))
            .map_or(f64::NAN, |s| s.pitch);
        self.phase = match Momentum::start(v, fling_min, pitch, d, now_ms) {
            Some(m) if n.get(dir).is_some() => Phase::Coast(Momentum {
                total: m.total + pending,
                ..m
            }),
            _ => Phase::Settle { pending },
        };
    }

    /// Stop now (no coast).
    pub fn cancel(&mut self) {
        self.phase = Phase::Idle;
    }

    /// Dragging or coasting (the rate is held).
    pub fn active(&self) -> bool {
        self.phase != Phase::Idle
    }

    pub fn dragging(&self) -> bool {
        matches!(self.phase, Phase::Drag { .. })
    }

    /// Coasting after the release.
    pub fn coasting(&self) -> bool {
        matches!(self.phase, Phase::Coast(_))
    }

    /// One frame: `d` = the current item's displacement now, `n` its
    /// neighbours, `can_select` = no selection is in flight.
    pub fn tick(&mut self, now_ms: u64, d: f64, n: &Neighbours, can_select: bool) -> FollowStep {
        let (want, done) = match &mut self.phase {
            Phase::Idle => return FollowStep::default(),
            Phase::Drag { pending } => {
                let p = *pending;
                *pending = 0.0;
                (p, false)
            }
            Phase::Settle { pending } => (*pending, true),
            Phase::Coast(m) => m.advance(now_ms),
        };
        let delta = resist(d, want, n);
        // A coast that runs into an end stops there.
        let done = done || (self.coasting() && (delta - want).abs() > 1e-9);
        let after = d + delta;
        let select = if can_select { crossing(after, n) } else { None };
        if done {
            self.phase = Phase::Idle;
        }
        FollowStep {
            delta,
            select,
            done,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CARD_W: f64 = 134.0;
    const CARD_H: f64 = 190.0;
    const LEFT: f64 = 439.0;

    /// Three rows of three cards, row tops 90 / 280 / 470 (indices 0..9).
    fn wheel() -> Vec<RowItem> {
        (0..9)
            .map(|i| {
                let x = LEFT + (i % 3) as f64 * CARD_W;
                let y = 90.0 + (i / 3) as f64 * CARD_H;
                RowItem {
                    index: i,
                    rect: (x, y, x + CARD_W, y + CARD_H),
                    selectable: true,
                }
            })
            .collect()
    }

    /// A one-row carousel of 244-wide cards, current (index 2) at x 518.
    fn carousel() -> Vec<RowItem> {
        (0..5)
            .map(|i| {
                let x = 30.0 + i as f64 * 244.0;
                RowItem {
                    index: i,
                    rect: (x, 225.0, x + 244.0, 467.0),
                    selectable: true,
                }
            })
            .collect()
    }

    fn step(index: usize, pitch: f64) -> Option<RowStep> {
        Some(RowStep { index, pitch })
    }

    #[test]
    fn neighbours_on_both_axes() {
        let n = neighbours(&wheel(), 4, Axis::Y);
        assert_eq!(n.earlier, step(1, 190.0));
        assert_eq!(n.later, step(7, 190.0));
        let n = neighbours(&carousel(), 2, Axis::X);
        assert_eq!(n.earlier, step(1, 244.0));
        assert_eq!(n.later, step(3, 244.0));
        // The carousel's ends.
        let n = neighbours(&carousel(), 4, Axis::X);
        assert_eq!((n.earlier.map(|s| s.index), n.later), (Some(3), None));
        assert_eq!(Axis::X.of((3.0, 4.0)), 3.0);
        assert_eq!(Axis::Y.of((3.0, 4.0)), 4.0);
    }

    #[test]
    fn crossing_at_half_a_pitch() {
        let n = neighbours(&wheel(), 4, Axis::Y);
        assert_eq!(crossing(-94.0, &n), None);
        assert_eq!(crossing(-96.0, &n), Some(LATER));
        assert_eq!(crossing(94.0, &n), None);
        assert_eq!(crossing(96.0, &n), Some(EARLIER));
        assert_eq!(crossing(f64::NAN, &n), None);
        // Header rows: the pitch of each side counts.
        let n = Neighbours {
            earlier: step(0, 32.0),
            later: step(9, 190.0),
        };
        assert_eq!(crossing(17.0, &n), Some(EARLIER));
        assert_eq!(crossing(-17.0, &n), None);
        // Nothing beyond: no crossing.
        assert_eq!(crossing(-500.0, &Neighbours::default()), None);
    }

    #[test]
    fn rebase_keeps_the_content_still_in_both_axes() {
        // Wheel: the finger pulled the content up 100 px (d = −100); the
        // selection moves one row later, whose rest place is 190 lower.
        let n = neighbours(&wheel(), 4, Axis::Y);
        let d = -100.0;
        let dir = crossing(d, &n).unwrap();
        let d2 = rebase(d, dir, n.get(dir).unwrap().pitch);
        assert_eq!(d2, 90.0);
        // The new current item sits where it already was drawn: rest + d2
        // = (old rest + pitch) + (d − … ) — 190 + (−100) = 90 relative to
        // the old rest, i.e. its own displacement is +90; no new crossing.
        assert_eq!(crossing(d2, &n), None);
        // Carousel: content dragged right 130 px → earlier column.
        let n = neighbours(&carousel(), 2, Axis::X);
        let dir = crossing(130.0, &n).unwrap();
        assert_eq!(dir, EARLIER);
        assert_eq!(rebase(130.0, dir, 244.0), -114.0);
    }

    #[test]
    fn resistance_past_the_ends() {
        let none = Neighbours::default();
        let both = Neighbours {
            earlier: step(0, 190.0),
            later: step(2, 190.0),
        };
        // With neighbours nothing is damped.
        assert_eq!(resist(-50.0, -30.0, &both), -30.0);
        // At the rest place with nothing later: half rate going out.
        assert_eq!(resist(0.0, -20.0, &none), -10.0);
        // Coming back is free.
        assert_eq!(
            resist(
                -40.0,
                25.0,
                &Neighbours {
                    earlier: step(0, 190.0),
                    later: None
                }
            ),
            25.0
        );
        // Free up to the rest place, damped after.
        let later_missing = Neighbours {
            earlier: step(0, 190.0),
            later: None,
        };
        assert_eq!(resist(30.0, -50.0, &later_missing), -30.0 - 10.0);
        // Bounded.
        let mut d = 0.0;
        for _ in 0..200 {
            d += resist(d, -40.0, &later_missing);
        }
        assert!(d >= -MAX_OVERSCROLL_PX && d < -100.0, "{d}");
        // Earlier side mirrors it.
        assert_eq!(
            resist(
                0.0,
                20.0,
                &Neighbours {
                    earlier: None,
                    later: step(1, 190.0)
                }
            ),
            10.0
        );
        assert_eq!(resist(f64::NAN, 1.0, &none), 0.0);
    }

    #[test]
    fn fling_distance_matches_the_row_stepped_fling() {
        // Step 6 live: 5481 px/s → 9 row steps; 2564 → 6; at fling_min → 1.
        let rows = |v: f64| fling_distance(v, 800.0, 190.0) / 190.0;
        assert!((rows(5481.0) - 9.62).abs() < 0.05, "{}", rows(5481.0));
        assert!((rows(2564.0) - 6.22).abs() < 0.05, "{}", rows(2564.0));
        assert!((rows(800.0) - 1.0).abs() < 1e-9);
        assert_eq!(fling_distance(799.0, 800.0, 190.0), 0.0);
        assert_eq!(fling_distance(f64::NAN, 800.0, 190.0), 0.0);
        assert!(rows(1e12) <= f64::from(wheel_math::FLING_MAX_STEPS));
        // The sign does not matter here.
        assert_eq!(
            fling_distance(-5481.0, 800.0, 190.0),
            fling_distance(5481.0, 800.0, 190.0)
        );
    }

    #[test]
    fn momentum_starts_at_the_release_speed_and_ends_on_an_item() {
        let m = Momentum::start(-5481.0, 800.0, 190.0, 0.0, 1000).unwrap();
        // 9.62 rows snapped to 10.
        assert_eq!(m.total(), -1900.0);
        assert!(
            (m.initial_speed() + 5481.0).abs() < 1.0,
            "{}",
            m.initial_speed()
        );
        // From a displaced start the end still lands on a row boundary.
        let m = Momentum::start(3000.0, 800.0, 190.0, 60.0, 0).unwrap();
        assert_eq!(((60.0 + m.total()) / 190.0).fract(), 0.0);
        assert!(m.total() > 0.0);
        assert!(Momentum::start(700.0, 800.0, 190.0, 0.0, 0).is_none());
        // Without a usable pitch: unsnapped.
        let m = Momentum::start(800.0, 800.0, f64::NAN, 0.0, 0);
        assert!(m.is_none() || m.is_some_and(|m| m.total().is_finite()));
    }

    #[test]
    fn momentum_is_time_based() {
        // The same coast stepped at 60 and 240 fps covers the same ground
        // by the same time, and finishes with exactly the total.
        let run = |fps: u64| {
            let mut m = Momentum::start(-4000.0, 800.0, 190.0, 0.0, 0).unwrap();
            let mut pos = 0.0;
            let mut at_300 = None;
            let mut t = 0;
            loop {
                t += 1000 / fps;
                let (d, done) = m.advance(t);
                pos += d;
                if at_300.is_none() && t >= 300 {
                    at_300 = Some(pos);
                }
                if done {
                    return (pos, at_300.unwrap_or(pos), t, m.total());
                }
            }
        };
        let (a, a300, ta, total) = run(60);
        let (b, b300, tb, _) = run(240);
        // The tail left to the game's easing is small.
        let left = COAST_STOP_SPEED * TAU_MAX_MS / 1000.0;
        assert!(
            (a - total).abs() < left && (b - total).abs() < left,
            "{a} {b} {total}"
        );
        assert!((a300 - b300).abs() < 40.0, "{a300} vs {b300}");
        assert!(ta.abs_diff(tb) < 40);
        // It decelerates.
        let mut m = Momentum::start(-4000.0, 800.0, 190.0, 0.0, 0).unwrap();
        let (d1, _) = m.advance(16);
        let _ = m.advance(400);
        let (d2, _) = m.advance(416);
        assert!(d1.abs() > d2.abs());
    }

    #[test]
    fn follow_drag_crosses_and_settles() {
        let n = neighbours(&wheel(), 4, Axis::Y);
        let mut f = Follow::new();
        assert_eq!(f.tick(0, 0.0, &n, true), FollowStep::default());
        f.begin();
        assert!(f.dragging());
        f.drag(-40.0);
        f.drag(-30.0);
        let s = f.tick(16, 0.0, &n, true);
        assert_eq!((s.delta, s.select, s.done), (-70.0, None, false));
        f.drag(-30.0);
        let s = f.tick(33, -70.0, &n, true);
        assert_eq!((s.delta, s.select), (-30.0, Some(LATER)));
        // A selection in flight holds the next crossing.
        f.drag(-200.0);
        assert_eq!(f.tick(50, 90.0 - 100.0, &n, false).select, None);
        // Slow release: one more tick applies the remainder and ends.
        f.drag(-5.0);
        f.release(100.0, 800.0, -10.0, &n, 60);
        let s = f.tick(66, -10.0, &n, true);
        assert_eq!((s.delta, s.done), (-5.0, true));
        assert!(!f.active());
    }

    #[test]
    fn follow_flick_coasts_and_crosses_as_it_goes() {
        let n = neighbours(&wheel(), 4, Axis::Y);
        let mut f = Follow::new();
        f.begin();
        f.release(-3000.0, 800.0, 0.0, &n, 0);
        assert!(f.coasting());
        // Simulate the controller: d moves with the deltas, re-bases on
        // every crossing (the next row is always there in this model).
        let mut d = 0.0;
        let mut rows = 0;
        let mut t = 0;
        loop {
            t += 16;
            let s = f.tick(t, d, &n, true);
            d += s.delta;
            if let Some(dir) = s.select {
                rows += 1;
                d = rebase(d, dir, 190.0);
            }
            if s.done {
                break;
            }
            assert!(t < 10_000);
        }
        let expect = (fling_distance(3000.0, 800.0, 190.0) / 190.0).round() as i32;
        assert_eq!(rows, expect);
        // Ends a few px short of the item the coast aimed at (the game's
        // easing settles the rest) — never past half a pitch.
        assert!(d.abs() < 20.0, "ends on the item: {d}");
        assert!(t < 3000, "no creeping tail: {t} ms");
    }

    #[test]
    fn follow_coast_stops_at_an_end_and_cancel_stops_everything() {
        let n = Neighbours {
            earlier: step(3, 244.0),
            later: None,
        };
        let mut f = Follow::new();
        f.begin();
        // Flick toward later items with none: no coast.
        f.release(-5000.0, 800.0, 0.0, &n, 0);
        let s = f.tick(16, 0.0, &n, true);
        assert!(s.done);
        // A coast that reaches the end mid-way stops there.
        let one = Neighbours {
            earlier: step(1, 244.0),
            later: step(3, 244.0),
        };
        f.begin();
        f.release(-5000.0, 800.0, 0.0, &one, 0);
        let s = f.tick(16, 0.0, &one, true);
        assert!(!s.done);
        let s = f.tick(32, -10.0, &n, true);
        assert!(s.done, "the later neighbour vanished");
        f.begin();
        f.cancel();
        assert!(!f.active());
        assert_eq!(f.tick(50, 0.0, &one, true), FollowStep::default());
    }
}
