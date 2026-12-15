//! Song-wheel motion planning (design R22, R23, §4.3 song_select
//! "Drag/fling/wheel") — the part of the row-stepped drag, fling and mouse
//! wheel that needs no game memory.
//!
//! - [`plan_step`]: one row step. The wheel is the game's flow layout:
//!   music rows of three cards, full-width header rows (Back, Filter, Sort,
//!   Menu), non-selectable fillers (space / blank cards), and — in a
//!   wrapping folder — a ring whose layout already places the far end next
//!   to the first item. Rows are the items sharing a top edge; the adjacent
//!   row in a direction is the nearest one holding a selectable item
//!   (fillers never form a target row), and the target is its selectable
//!   item whose centre x is nearest the current item's. The step's **row
//!   pitch** is the distance between the two rows' top edges: the finger
//!   travel one step takes, and the distance the game's easing then scrolls.
//!   Every item carries the same scroll offset, so the geometry relative to
//!   the current item holds mid-ease.
//! - [`Fling`]: decaying row steps after a fast release — the first at
//!   release, then gaps of [`FLING_FIRST_GAP_MS`] growing ×[`FLING_GROWTH`]
//!   while the planned speed (the release speed, divided by the same factor
//!   per step) stays at or above `fling_min_px_s`.
//! - [`WheelMotion`]: drag travel, pending mouse-wheel rows and a fling,
//!   turned into at most one step per [`WheelMotion::next`] call (once per
//!   frame). Natural scrolling: a finger moving up brings later rows; a
//!   wheel turned away from the user (positive rows) goes to earlier rows.
//!   Drag comes first, then the wheel, then a due fling; a direction with
//!   no adjacent row (the end of a non-wrapping list) ends that motion.
//!
//! The wheel's sub-notch accumulation (trackpads) happens in
//! `touch_input::gesture` before rows reach this file.
//!
//! Pure and `crate::`-free; mounted by `scripts/validate_touch_controls.sh`.

/// A canvas rectangle `(x0, y0, x1, y1)`.
pub type Area = (f64, f64, f64, f64);

/// Step direction: later rows (below the current one).
pub const LATER: i32 = 1;
/// Step direction: earlier rows (above).
pub const EARLIER: i32 = -1;
/// Items whose top edges differ by at most this share a row.
pub const ROW_TOLERANCE_PX: f64 = 2.0;
/// A step never takes less finger travel than this.
pub const MIN_PITCH_PX: f64 = 16.0;
/// Gap before a fling's second step.
pub const FLING_FIRST_GAP_MS: f64 = 60.0;
/// Growth of the gap (and decay of the planned speed) per fling step.
pub const FLING_GROWTH: f64 = 1.25;
/// Longest fling (steps).
pub const FLING_MAX_STEPS: u32 = 32;
/// Pending mouse-wheel rows are bounded at this (either direction).
pub const MAX_PENDING_ROWS: i32 = 20;
/// Unconverted drag travel is bounded at this (either direction).
pub const MAX_TRAVEL_PX: f64 = 4000.0;

/// One grid child as the planner sees it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RowItem {
    /// Child slot in the grid.
    pub index: usize,
    pub rect: Area,
    /// A wheel item the game can select (class, enabled, on screen).
    pub selectable: bool,
}

/// A planned row step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RowStep {
    /// The child slot to select.
    pub index: usize,
    /// Distance between the current and target rows' top edges.
    pub pitch: f64,
}

fn finite(r: Area) -> bool {
    r.0.is_finite() && r.1.is_finite() && r.2.is_finite() && r.3.is_finite()
}

fn centre_x(r: Area) -> f64 {
    (r.0 + r.2) / 2.0
}

/// The step from `current` one row in `dir` ([`LATER`] / [`EARLIER`]);
/// `None` without a current item or an adjacent selectable row.
pub fn plan_step(items: &[RowItem], current: usize, dir: i32) -> Option<RowStep> {
    let cur = items
        .iter()
        .find(|i| i.index == current && finite(i.rect))?;
    let top = cur.rect.1;
    let candidate = |i: &&RowItem| {
        i.selectable
            && i.index != current
            && finite(i.rect)
            && i.rect.3 - i.rect.1 >= 1.0
            && (i.rect.1 - top) * f64::from(dir.signum()) > ROW_TOLERANCE_PX
    };
    let row_top = items
        .iter()
        .filter(candidate)
        .map(|i| i.rect.1)
        .min_by(|a, b| (a - top).abs().total_cmp(&(b - top).abs()))?;
    let cx = centre_x(cur.rect);
    let target = items
        .iter()
        .filter(candidate)
        .filter(|i| (i.rect.1 - row_top).abs() <= ROW_TOLERANCE_PX)
        .min_by(|a, b| {
            (centre_x(a.rect) - cx)
                .abs()
                .total_cmp(&(centre_x(b.rect) - cx).abs())
                .then(a.index.cmp(&b.index))
        })?;
    Some(RowStep {
        index: target.index,
        pitch: (row_top - top).abs().max(MIN_PITCH_PX),
    })
}

/// The step direction a vertical finger travel asks for (finger up =
/// later rows).
pub fn finger_dir(dy: f64) -> i32 {
    if dy < 0.0 {
        LATER
    } else {
        EARLIER
    }
}

/// The step direction of mouse-wheel rows (positive = wheel away from the
/// user = earlier rows).
pub fn wheel_dir(rows: i32) -> i32 {
    if rows > 0 {
        EARLIER
    } else {
        LATER
    }
}

/// Decaying row steps after a fast release.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fling {
    dir: i32,
    speed: f64,
    min_speed: f64,
    gap_ms: f64,
    next_ms: u64,
    steps: u32,
}

impl Fling {
    /// A fling from the release's vertical velocity (canvas px/s), or
    /// `None` when it is slower than `min_speed`. The first step is due at
    /// `now_ms`.
    pub fn start(vy: f64, min_speed: f64, now_ms: u64) -> Option<Self> {
        let speed = vy.abs();
        let min_speed = if min_speed.is_finite() {
            min_speed.max(1.0)
        } else {
            return None;
        };
        if !speed.is_finite() || speed < min_speed {
            return None;
        }
        Some(Self {
            dir: finger_dir(vy),
            speed,
            min_speed,
            gap_ms: FLING_FIRST_GAP_MS,
            next_ms: now_ms,
            steps: 0,
        })
    }

    pub fn dir(&self) -> i32 {
        self.dir
    }

    pub fn due(&self, now_ms: u64) -> bool {
        now_ms >= self.next_ms
    }

    /// A step ran at `now_ms`: schedule the next. `false` = the fling is
    /// over.
    pub fn stepped(&mut self, now_ms: u64) -> bool {
        self.steps += 1;
        self.speed /= FLING_GROWTH;
        if self.speed < self.min_speed || self.steps >= FLING_MAX_STEPS {
            return false;
        }
        self.next_ms = (now_ms as f64 + self.gap_ms).round() as u64;
        self.gap_ms *= FLING_GROWTH;
        true
    }
}

/// Offsets (ms from release) of every step of a fling run on time.
pub fn fling_schedule(vy: f64, min_speed: f64) -> Vec<u64> {
    let mut out = Vec::new();
    let Some(mut f) = Fling::start(vy, min_speed, 0) else {
        return out;
    };
    loop {
        let t = f.next_ms;
        out.push(t);
        if !f.stepped(t) {
            return out;
        }
    }
}

/// Drag travel, pending wheel rows and a fling → paced row steps.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WheelMotion {
    dragging: bool,
    /// Finger travel not yet turned into steps (canvas px, + = down).
    travel: f64,
    /// Pending wheel steps (+ = later rows).
    wheel_steps: i32,
    fling: Option<Fling>,
}

impl WheelMotion {
    pub const fn new() -> Self {
        Self {
            dragging: false,
            travel: 0.0,
            wheel_steps: 0,
            fling: None,
        }
    }

    /// A drag on the wheel began (drops any other motion).
    pub fn drag_start(&mut self) {
        self.cancel();
        self.dragging = true;
    }

    /// The finger moved `dy` canvas px (+ = down) during the drag.
    pub fn drag(&mut self, dy: f64) {
        if self.dragging && dy.is_finite() {
            self.travel = (self.travel + dy).clamp(-MAX_TRAVEL_PX, MAX_TRAVEL_PX);
        }
    }

    /// The drag ended with vertical release velocity `vy` (px/s; 0 = no
    /// fling): whole pitches still pending run, the remainder is dropped,
    /// then the fling (if fast enough).
    pub fn drag_end(&mut self, vy: f64, fling_min: f64, now_ms: u64) {
        if !self.dragging {
            return;
        }
        self.dragging = false;
        self.fling = Fling::start(vy, fling_min, now_ms);
    }

    /// Mouse-wheel `rows` (positive = away from the user). Ends a fling; a
    /// reversal replaces what is pending.
    pub fn wheel(&mut self, rows: i32) {
        if rows == 0 {
            return;
        }
        self.fling = None;
        let steps = rows.saturating_neg();
        if self.wheel_steps.signum() != steps.signum() {
            self.wheel_steps = 0;
        }
        self.wheel_steps = self
            .wheel_steps
            .saturating_add(steps)
            .clamp(-MAX_PENDING_ROWS, MAX_PENDING_ROWS);
    }

    /// Stop everything (new contact, scene or window change, dropped step).
    pub fn cancel(&mut self) {
        *self = Self::new();
    }

    pub fn dragging(&self) -> bool {
        self.dragging
    }

    /// Nothing pending or in flight.
    pub fn is_idle(&self) -> bool {
        !self.dragging && self.travel == 0.0 && self.wheel_steps == 0 && self.fling.is_none()
    }

    /// At most one step now: its direction and `plan`'s payload. `plan(dir)`
    /// returns the step one row in `dir` and its pitch, or `None` when there
    /// is no adjacent row.
    pub fn next<S>(
        &mut self,
        now_ms: u64,
        mut plan: impl FnMut(i32) -> Option<(S, f64)>,
    ) -> Option<(i32, S)> {
        if self.travel != 0.0 {
            let dir = finger_dir(self.travel);
            match plan(dir) {
                None => {
                    self.travel = 0.0;
                    return None;
                }
                Some((s, pitch)) => {
                    let pitch = if pitch.is_finite() {
                        pitch.max(MIN_PITCH_PX)
                    } else {
                        MIN_PITCH_PX
                    };
                    if self.travel.abs() >= pitch {
                        self.travel += f64::from(dir) * pitch;
                        return Some((dir, s));
                    }
                    if self.dragging {
                        return None;
                    }
                    self.travel = 0.0;
                }
            }
        }
        if self.dragging {
            return None;
        }
        if self.wheel_steps != 0 {
            let dir = self.wheel_steps.signum();
            return match plan(dir) {
                None => {
                    self.wheel_steps = 0;
                    None
                }
                Some((s, _)) => {
                    self.wheel_steps -= dir;
                    Some((dir, s))
                }
            };
        }
        let mut fling = self.fling?;
        if !fling.due(now_ms) {
            return None;
        }
        let dir = fling.dir();
        match plan(dir) {
            None => {
                self.fling = None;
                None
            }
            Some((s, _)) => {
                self.fling = fling.stepped(now_ms).then_some(fling);
                Some((dir, s))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CARD_W: f64 = 134.0;
    const CARD_H: f64 = 190.0;
    const LEFT: f64 = 439.0;

    /// A music card in `col` (0..3) of a row whose top is `top`.
    fn card(index: usize, col: usize, top: f64) -> RowItem {
        let x = LEFT + col as f64 * CARD_W;
        RowItem {
            index,
            rect: (x, top, x + CARD_W, top + CARD_H),
            selectable: true,
        }
    }

    /// A full-width header row item.
    fn header(index: usize, top: f64, h: f64, selectable: bool) -> RowItem {
        RowItem {
            index,
            rect: (LEFT, top, LEFT + 402.0, top + h),
            selectable,
        }
    }

    /// Three rows of three cards: indices 0..9, tops 90 / 280 / 470.
    fn grid() -> Vec<RowItem> {
        (0..9)
            .map(|i| card(i, i % 3, 90.0 + (i / 3) as f64 * CARD_H))
            .collect()
    }

    #[test]
    fn nearest_column_in_the_next_row() {
        let items = grid();
        assert_eq!(
            plan_step(&items, 5, LATER),
            Some(RowStep {
                index: 8,
                pitch: 190.0
            })
        );
        assert_eq!(
            plan_step(&items, 5, EARLIER),
            Some(RowStep {
                index: 2,
                pitch: 190.0
            })
        );
        assert_eq!(plan_step(&items, 3, LATER).map(|s| s.index), Some(6));
    }

    #[test]
    fn a_short_row_lands_on_its_nearest_card() {
        // The last row holds one card and two blanks.
        let mut items = grid();
        items.truncate(6);
        items.push(card(6, 0, 470.0));
        for (i, col) in [(7, 1), (8, 2)] {
            let mut b = card(i, col, 470.0);
            b.selectable = false;
            items.push(b);
        }
        assert_eq!(plan_step(&items, 5, LATER).map(|s| s.index), Some(6));
    }

    #[test]
    fn header_rows_are_full_width() {
        // Back (402×74) at 280, then a card row at 354.
        let items = vec![
            header(0, 280.0, 74.0, true),
            card(1, 0, 354.0),
            card(2, 1, 354.0),
            card(3, 2, 354.0),
        ];
        assert_eq!(
            plan_step(&items, 0, LATER),
            Some(RowStep {
                index: 2,
                pitch: 74.0
            })
        );
        // From any card up to the header.
        assert_eq!(
            plan_step(&items, 3, EARLIER),
            Some(RowStep {
                index: 0,
                pitch: 74.0
            })
        );
    }

    #[test]
    fn fillers_never_form_a_row() {
        // Back 74, a 7-px space card, Filter 32, a zero-height Sort card.
        let items = vec![
            header(0, 280.0, 74.0, true),
            header(1, 354.0, 7.0, false),
            header(2, 361.0, 32.0, true),
            header(3, 393.0, 0.0, true),
            card(4, 0, 393.0),
        ];
        assert_eq!(
            plan_step(&items, 0, LATER),
            Some(RowStep {
                index: 2,
                pitch: 81.0
            })
        );
        assert_eq!(plan_step(&items, 2, LATER).map(|s| s.index), Some(4));
        assert_eq!(
            plan_step(&items, 2, EARLIER),
            Some(RowStep {
                index: 0,
                pitch: 81.0
            })
        );
    }

    #[test]
    fn the_ring_wraps_by_geometry() {
        // ALL MUSIC: Back (index 0) is current; the ring's last row (Menu,
        // index 1492, 32 high) is laid out right above it.
        let items = vec![
            header(1491, 241.0, 7.0, false),
            header(1492, 248.0, 32.0, true),
            header(0, 280.0, 74.0, true),
            header(1, 354.0, 7.0, false),
            header(2, 361.0, 32.0, true),
        ];
        assert_eq!(
            plan_step(&items, 0, EARLIER),
            Some(RowStep {
                index: 1492,
                pitch: 32.0
            })
        );
        assert_eq!(plan_step(&items, 1492, LATER).map(|s| s.index), Some(0));
    }

    #[test]
    fn no_step_past_the_end_or_without_a_current_item() {
        let items = grid();
        assert_eq!(plan_step(&items, 7, LATER), None);
        assert_eq!(plan_step(&items, 1, EARLIER), None);
        assert_eq!(plan_step(&items, 99, LATER), None);
        assert_eq!(plan_step(&[], 0, LATER), None);
        let mut nan = grid();
        nan[4].rect.1 = f64::NAN;
        assert_eq!(plan_step(&nan, 4, LATER), None);
    }

    #[test]
    fn ties_prefer_the_lower_index_and_pitch_has_a_floor() {
        // Current centred between two cards of the next row.
        let items = vec![
            RowItem {
                index: 0,
                rect: (500.0, 100.0, 600.0, 110.0),
                selectable: true,
            },
            RowItem {
                index: 2,
                rect: (550.0, 105.0, 650.0, 200.0),
                selectable: true,
            },
            RowItem {
                index: 1,
                rect: (450.0, 105.0, 550.0, 200.0),
                selectable: true,
            },
        ];
        assert_eq!(
            plan_step(&items, 0, LATER),
            Some(RowStep {
                index: 1,
                pitch: MIN_PITCH_PX
            })
        );
    }

    #[test]
    fn directions() {
        assert_eq!(finger_dir(-5.0), LATER);
        assert_eq!(finger_dir(5.0), EARLIER);
        assert_eq!(wheel_dir(1), EARLIER);
        assert_eq!(wheel_dir(-2), LATER);
    }

    #[test]
    fn fling_schedule_decays() {
        let s = fling_schedule(-6000.0, 800.0);
        assert_eq!(s.len(), 10);
        assert_eq!(&s[..4], &[0, 60, 135, 229]);
        let gaps: Vec<u64> = s.windows(2).map(|w| w[1] - w[0]).collect();
        assert!(gaps.windows(2).all(|g| g[1] > g[0]));
        // At the threshold: one step; below: none.
        assert_eq!(fling_schedule(800.0, 800.0), vec![0]);
        assert_eq!(fling_schedule(1000.0, 800.0).len(), 2);
        assert!(fling_schedule(799.0, 800.0).is_empty());
        assert!(fling_schedule(f64::NAN, 800.0).is_empty());
    }

    #[test]
    fn fling_direction_follows_the_finger() {
        assert_eq!(Fling::start(-900.0, 800.0, 0).map(|f| f.dir()), Some(LATER));
        assert_eq!(
            Fling::start(900.0, 800.0, 0).map(|f| f.dir()),
            Some(EARLIER)
        );
        assert_eq!(Fling::start(0.0, 800.0, 0), None);
    }

    /// A plan that always finds a row at `pitch`, payload = direction.
    fn rows(pitch: f64) -> impl FnMut(i32) -> Option<(i32, f64)> {
        move |dir| Some((dir, pitch))
    }

    fn run(m: &mut WheelMotion, now: u64, pitch: f64) -> Option<i32> {
        m.next(now, rows(pitch)).map(|(d, _)| d)
    }

    #[test]
    fn drag_steps_one_row_per_pitch_and_call() {
        let mut m = WheelMotion::new();
        m.drag_start();
        m.drag(-200.0);
        m.drag(-275.0); // 2.5 pitches up
        assert_eq!(run(&mut m, 0, 190.0), Some(LATER));
        assert_eq!(run(&mut m, 16, 190.0), Some(LATER));
        assert_eq!(run(&mut m, 33, 190.0), None);
        // Half a pitch more completes the third row.
        m.drag(-100.0);
        assert_eq!(run(&mut m, 50, 190.0), Some(LATER));
        // Reversal: the finger comes back down.
        m.drag(300.0);
        assert_eq!(run(&mut m, 66, 190.0), Some(EARLIER));
        assert_eq!(run(&mut m, 83, 190.0), None);
        assert!(m.dragging());
    }

    #[test]
    fn drag_end_drops_the_remainder_after_whole_pitches() {
        let mut m = WheelMotion::new();
        m.drag_start();
        m.drag(-500.0);
        m.drag_end(0.0, 800.0, 0);
        assert_eq!(run(&mut m, 0, 190.0), Some(LATER));
        assert_eq!(run(&mut m, 16, 190.0), Some(LATER));
        assert_eq!(run(&mut m, 33, 190.0), None);
        assert!(m.is_idle());
    }

    #[test]
    fn the_end_of_the_list_stops_a_drag() {
        let mut m = WheelMotion::new();
        m.drag_start();
        m.drag(-1000.0);
        assert_eq!(m.next(0, |_| None::<(i32, f64)>), None);
        assert_eq!(run(&mut m, 16, 190.0), None);
    }

    #[test]
    fn drag_input_outside_a_drag_is_ignored() {
        let mut m = WheelMotion::new();
        m.drag(-500.0);
        m.drag_end(-5000.0, 800.0, 0);
        assert!(m.is_idle());
        assert_eq!(run(&mut m, 0, 190.0), None);
    }

    #[test]
    fn wheel_rows_step_once_per_call() {
        let mut m = WheelMotion::new();
        m.wheel(-3); // toward the user: later rows
        assert_eq!(run(&mut m, 0, 190.0), Some(LATER));
        assert_eq!(run(&mut m, 16, 190.0), Some(LATER));
        assert_eq!(run(&mut m, 33, 190.0), Some(LATER));
        assert_eq!(run(&mut m, 50, 190.0), None);
        m.wheel(2);
        m.wheel(-1); // reversal replaces the pending rows
        assert_eq!(run(&mut m, 66, 190.0), Some(LATER));
        assert!(m.is_idle());
        m.wheel(1000);
        let mut n = 0;
        while run(&mut m, 100, 190.0).is_some() {
            n += 1;
        }
        assert_eq!(n, MAX_PENDING_ROWS);
    }

    #[test]
    fn the_end_of_the_list_drops_wheel_rows() {
        let mut m = WheelMotion::new();
        m.wheel(5);
        assert_eq!(m.next(0, |_| None::<(i32, f64)>), None);
        assert!(m.is_idle());
    }

    #[test]
    fn a_fling_follows_the_drag_and_slows_down() {
        let mut m = WheelMotion::new();
        m.drag_start();
        m.drag(-190.0);
        m.drag_end(-1000.0, 800.0, 1000);
        // The drag's own row first, then the fling's steps on schedule.
        assert_eq!(run(&mut m, 1000, 190.0), Some(LATER));
        assert_eq!(run(&mut m, 1016, 190.0), Some(LATER));
        assert_eq!(run(&mut m, 1033, 190.0), None);
        assert_eq!(run(&mut m, 1076, 190.0), Some(LATER)); // 1016 + 60
        assert!(m.is_idle());
    }

    #[test]
    fn a_fling_stops_at_the_end_of_the_list_and_on_cancel() {
        let mut m = WheelMotion::new();
        m.drag_start();
        m.drag_end(6000.0, 800.0, 0);
        assert_eq!(run(&mut m, 0, 190.0), Some(EARLIER));
        assert_eq!(m.next(100, |_| None::<(i32, f64)>), None);
        assert!(m.is_idle());
        m.drag_start();
        m.drag_end(6000.0, 800.0, 0);
        m.cancel();
        assert_eq!(run(&mut m, 0, 190.0), None);
        // A wheel turn replaces a fling.
        m.drag_start();
        m.drag_end(-6000.0, 800.0, 0);
        m.wheel(1);
        assert_eq!(run(&mut m, 0, 190.0), Some(EARLIER));
        assert!(m.is_idle());
        // A new drag replaces it too.
        m.drag_start();
        m.drag_end(-6000.0, 800.0, 0);
        m.drag_start();
        assert_eq!(run(&mut m, 0, 190.0), None);
    }

    #[test]
    fn the_planner_payload_is_returned() {
        let items = grid();
        let mut m = WheelMotion::new();
        m.wheel(-1);
        let step = m.next(0, |dir| {
            plan_step(&items, 4, dir).map(|s| (s.index, s.pitch))
        });
        assert_eq!(step, Some((LATER, 7)));
    }
}
