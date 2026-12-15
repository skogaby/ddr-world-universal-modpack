//! Gestures: contacts → taps, long presses, drags, flings, swipes,
//! double-taps, wheel rows and secondary clicks (`services::touch_input`).
//!
//! [`Recognizer`] owns the [`ContactTracker`] and runs one state machine per
//! contact (design §5.3):
//!
//! - **Pressed** — the contact is down within its slop (`tap_slop`, or
//!   `mouse_slop` for a mouse that is not a touchscreen). Held for
//!   `long_press_ms` while not provisionally lifted → **LongPress** (if
//!   requested), and the contact later ends with a Cancel. Ends (its lift grace
//!   expired) still within slop → **Tap** at the point it landed.
//! - Leaving the slop → **DragStart** at the exit point and **Drag** deltas
//!   measured from it, so the slop travel never shows up as a jump (if drag
//!   is requested; otherwise the contact is merely "moved" and can still
//!   end as a swipe). The end → **DragEnd** with the release velocity over
//!   the last 100 ms when it is a fling (≥ `fling_min`, capped at
//!   [`FLING_MAX_PX_S`]), else zero.
//! - **Swipe** (if requested), at the end of a moved contact: travel ≥
//!   [`SWIPE_MIN_PX`] on the major axis, drift on the other < half of it,
//!   down → lift within [`SWIPE_MAX_MS`], and no other contact down at any
//!   point of its life.
//! - **DoubleTap** (if requested): a Tap whose Down came after the previous
//!   Tap's lift grace expired, ≤ [`DOUBLE_TAP_MS`] after that lift and ≤
//!   [`DOUBLE_TAP_PX`] from it; neither tap held over
//!   [`GESTURE_HOLD_MAX_MS`] or overlapping another contact. Reported at the
//!   first tap's point, after the second Tap. Pairs never chain.
//! - **Wheel** deltas accumulate per [`WHEEL_DELTA`] (trackpads send
//!   sub-notch deltas; a reversal drops the partial notch) and report
//!   `notches × wheel_rows_per_notch` rows, positive = wheel away from the
//!   user; horizontal wheel deltas (`WM_MOUSEHWHEEL`, D32) accumulate apart
//!   and report **HWheel** columns, positive = right. **Secondary** passes
//!   through ([`SecondaryBy::RightClick`]).
//! - **Two-finger tap** (if requested; R11a) → **Secondary**
//!   ([`SecondaryBy::TwoFingerTap`]) at the midpoint of the two Downs. A
//!   lone Touch / Pen Down is a *candidate*; the next Down pairs with it
//!   when it lands ≤ [`TWO_FINGER_PAIR_MS`] after it and ≤
//!   [`TWO_FINGER_PAIR_PX`] from it while the candidate is still in its
//!   tap phase (down, or lifted ≤ [`TWO_FINGER_GAP_MS`] before — so a quick
//!   one-finger double tap never pairs). Mouse contacts never pair. Paired
//!   contacts emit no Tap / LongPress / Drag and close with a Cancel each;
//!   the Secondary follows the second close unless the pair died: a finger
//!   left its slop, a third contact landed, a contact was cancelled, or a
//!   finger lifted later than [`TWO_FINGER_LIFT_MS`] after the first Down.
//!   A candidate's Tap whose lift grace would end before pairing becomes
//!   impossible (grace < [`TWO_FINGER_GAP_MS`]) is held until then, and
//!   flushed before an unrelated Down.
//!
//! The lift grace makes every end provisional, so Tap / DragEnd / Swipe /
//! DoubleTap are emitted when the grace expires; a flutter re-attach just
//! continues the contact. Every contact that produced a Down is closed by
//! exactly one Tap, DragEnd (a Swipe may follow it), Swipe or **Cancel** —
//! a contact that long-pressed, or moved without a requested drag or a
//! matching swipe, ends with a Cancel — so a consumer that claimed the
//! contact always learns it is over. Checks that depend on time also run against
//! event timestamps (a long press reached before a late-delivered lift
//! still fires), so a stalled frame's batch reads the same as live input.
//!
//! The active controller's [`ShapeSet`] gates drag, long press, swipe,
//! double-tap and two-finger tap: a shape it didn't request is never emitted.
//!
//! Pure; mounted by `scripts/validate_touch_controls.sh`.

use super::contacts::{ContactEvent, ContactTracker, GraceParams, RawEvent, Source, MAX_CONTACTS};
use super::coords::{CanvasMap, CanvasPt};

/// Fling speeds are capped here.
pub const FLING_MAX_PX_S: f32 = 6000.0;
/// Minimum swipe travel on its major axis (a quarter of the canvas width).
pub const SWIPE_MIN_PX: f32 = 320.0;
/// A swipe is down → lift within this.
pub const SWIPE_MAX_MS: u64 = 700;
/// A contact held longer never takes part in a swipe or double-tap.
pub const GESTURE_HOLD_MAX_MS: u64 = 1000;
/// Longest first lift → second down of a double-tap.
pub const DOUBLE_TAP_MS: u64 = 400;
/// Farthest apart the two taps of a double-tap land.
pub const DOUBLE_TAP_PX: f32 = 80.0;
/// `WM_MOUSEWHEEL` delta of one notch.
pub const WHEEL_DELTA: i32 = 120;
/// Two-finger tap: the second finger lands at most this long after the
/// first (R11a)…
pub const TWO_FINGER_PAIR_MS: u64 = 150;
/// …and at most this far from it.
pub const TWO_FINGER_PAIR_PX: f32 = 400.0;
/// Both fingers lift at most this long after the first Down.
pub const TWO_FINGER_LIFT_MS: u64 = 500;
/// A first finger that already lifted still pairs when it lifted at most
/// this long before the second landed (IR flutter); a quicker one-finger
/// double tap does not.
pub const TWO_FINGER_GAP_MS: u64 = 50;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Left,
    Right,
    Up,
    Down,
}

/// What consumers receive.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TouchEvent {
    Down {
        contact: u32,
        at: CanvasPt,
        source: Source,
    },
    Tap {
        contact: u32,
        at: CanvasPt,
    },
    LongPress {
        contact: u32,
        at: CanvasPt,
    },
    DragStart {
        contact: u32,
        at: CanvasPt,
    },
    Drag {
        contact: u32,
        at: CanvasPt,
        delta: (f32, f32),
    },
    DragEnd {
        contact: u32,
        at: CanvasPt,
        velocity: (f32, f32),
    },
    /// Only when requested.
    Swipe {
        contact: u32,
        start: CanvasPt,
        dir: Direction,
    },
    /// Only when requested.
    DoubleTap {
        at: CanvasPt,
    },
    Wheel {
        at: CanvasPt,
        rows: i32,
    },
    /// Horizontal wheel / trackpad scroll (positive = right).
    HWheel {
        at: CanvasPt,
        cols: i32,
    },
    /// Back: a right click, or a two-finger tap (only when requested).
    Secondary {
        at: CanvasPt,
        by: SecondaryBy,
    },
    Cancel {
        contact: u32,
    },
}

/// What produced a [`TouchEvent::Secondary`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SecondaryBy {
    RightClick,
    TwoFingerTap,
}

impl TouchEvent {
    /// The contact the event belongs to (`None` for wheel, secondary and
    /// double-tap, which outlive their contacts).
    pub fn contact(&self) -> Option<u32> {
        match *self {
            TouchEvent::Down { contact, .. }
            | TouchEvent::Tap { contact, .. }
            | TouchEvent::LongPress { contact, .. }
            | TouchEvent::DragStart { contact, .. }
            | TouchEvent::Drag { contact, .. }
            | TouchEvent::DragEnd { contact, .. }
            | TouchEvent::Swipe { contact, .. }
            | TouchEvent::Cancel { contact } => Some(contact),
            TouchEvent::DoubleTap { .. }
            | TouchEvent::Wheel { .. }
            | TouchEvent::HWheel { .. }
            | TouchEvent::Secondary { .. } => None,
        }
    }
}

/// A consumer's answer to a Down: `Claimed` owns the contact.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Claim {
    Pass,
    Claimed,
}

/// Recognizer thresholds (canvas px, ms, px/s).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GestureParams {
    pub tap_slop: f32,
    pub mouse_slop: f32,
    pub long_press_ms: u32,
    pub fling_min: f32,
    pub grace_touch_ms: u32,
    pub grace_mouse_ms: u32,
    pub mouse_is_touchscreen: bool,
    pub wheel_rows_per_notch: i32,
}

impl Default for GestureParams {
    fn default() -> Self {
        Self {
            tap_slop: 20.0,
            mouse_slop: 8.0,
            long_press_ms: 500,
            fling_min: 800.0,
            grace_touch_ms: 150,
            grace_mouse_ms: 0,
            mouse_is_touchscreen: false,
            wheel_rows_per_notch: 1,
        }
    }
}

impl GestureParams {
    pub fn slop(&self, source: Source) -> f32 {
        match source {
            Source::Mouse if !self.mouse_is_touchscreen => self.mouse_slop,
            _ => self.tap_slop,
        }
    }

    pub fn grace(&self) -> GraceParams {
        GraceParams {
            touch_ms: self.grace_touch_ms,
            mouse_ms: self.grace_mouse_ms,
            mouse_is_touchscreen: self.mouse_is_touchscreen,
        }
    }
}

/// The shapes the active controller wants recognized.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ShapeSet {
    pub drag: bool,
    pub long_press: bool,
    pub swipe: bool,
    pub double_tap: bool,
    pub two_finger_tap: bool,
}

impl ShapeSet {
    pub const TAP_ONLY: ShapeSet = ShapeSet {
        drag: false,
        long_press: false,
        swipe: false,
        double_tap: false,
        two_finger_tap: false,
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Pressed,
    LongPressed,
    Dragging,
    /// Left the slop with drag not requested.
    Moved,
}

#[derive(Clone, Copy, Debug)]
struct LiftInfo {
    at: CanvasPt,
    t_ms: u64,
    velocity: (f32, f32),
}

#[derive(Clone, Copy, Debug)]
struct Track {
    contact: u32,
    source: Source,
    down_at: CanvasPt,
    down_t: u64,
    last_at: CanvasPt,
    phase: Phase,
    lifted: Option<LiftInfo>,
    /// Another contact was down at some point of this one's life.
    multi: bool,
    /// Part of a two-finger tap: emits nothing but its closing Cancel.
    paired: bool,
}

#[derive(Clone, Copy, Debug)]
struct TapRecord {
    at: CanvasPt,
    lift_t: u64,
    grace_ms: u32,
    eligible: bool,
}

/// A lone Touch / Pen contact a second finger could still pair with.
#[derive(Clone, Copy, Debug)]
struct Candidate {
    contact: u32,
    at: CanvasPt,
    down_t: u64,
}

/// Two paired contacts until both have closed.
#[derive(Clone, Copy, Debug)]
struct Pair {
    mid: CanvasPt,
    /// Latest lift that still counts.
    deadline: u64,
    dead: bool,
    /// Members not closed yet.
    open: u8,
}

/// A candidate's Tap that ended before a second finger could no longer
/// pair (a lift grace shorter than the pairing window).
#[derive(Clone, Copy, Debug)]
struct HeldTap {
    track: Track,
    lift: LiftInfo,
    due: u64,
}

/// Raw events → [`TouchEvent`]s (see the module doc).
pub struct Recognizer {
    tracker: ContactTracker,
    params: GestureParams,
    shapes: ShapeSet,
    tracks: [Option<Track>; MAX_CONTACTS],
    last_tap: Option<TapRecord>,
    wheel_acc: i32,
    hwheel_acc: i32,
    scratch: Vec<ContactEvent>,
    candidate: Option<Candidate>,
    pair: Option<Pair>,
    held: Option<HeldTap>,
}

impl Recognizer {
    pub fn new(params: GestureParams) -> Self {
        Self {
            tracker: ContactTracker::new(params.grace()),
            params,
            shapes: ShapeSet::TAP_ONLY,
            tracks: [None; MAX_CONTACTS],
            last_tap: None,
            wheel_acc: 0,
            hwheel_acc: 0,
            scratch: Vec::with_capacity(64),
            candidate: None,
            pair: None,
            held: None,
        }
    }

    pub fn params(&self) -> GestureParams {
        self.params
    }

    pub fn set_params(&mut self, params: GestureParams) {
        self.params = params;
        self.tracker.set_grace(params.grace());
    }

    pub fn shapes(&self) -> ShapeSet {
        self.shapes
    }

    pub fn set_shapes(&mut self, shapes: ShapeSet) {
        self.shapes = shapes;
        if !shapes.two_finger_tap {
            self.candidate = None;
        }
    }

    /// Handle a batch of raw events (one frame's drain), in order.
    pub fn feed(&mut self, raws: &[RawEvent], map: &CanvasMap, out: &mut Vec<TouchEvent>) {
        let mut scratch = std::mem::take(&mut self.scratch);
        scratch.clear();
        for raw in raws {
            self.tracker.feed(raw, map, &mut scratch);
        }
        for ev in &scratch {
            self.on_contact(*ev, out);
        }
        self.scratch = scratch;
    }

    /// Advance time: expire lift graces and fire long presses due by `now_ms`.
    pub fn tick(&mut self, now_ms: u64, out: &mut Vec<TouchEvent>) {
        let mut scratch = std::mem::take(&mut self.scratch);
        scratch.clear();
        self.tracker.tick(now_ms, &mut scratch);
        for ev in &scratch {
            self.on_contact(*ev, out);
        }
        self.scratch = scratch;
        self.flush_held_due(now_ms, out);
        for track in self.tracks.iter_mut().flatten() {
            Self::check_long_press(self.params, self.shapes, track, now_ms, out);
        }
    }

    /// Cancel every contact and pending gesture.
    pub fn cancel_all(&mut self, out: &mut Vec<TouchEvent>) {
        if let Some(p) = self.pair.as_mut() {
            p.dead = true;
        }
        if let Some(h) = self.held.take() {
            out.push(TouchEvent::Cancel {
                contact: h.track.contact,
            });
        }
        let mut scratch = std::mem::take(&mut self.scratch);
        scratch.clear();
        self.tracker.cancel_all(&mut scratch);
        for ev in &scratch {
            self.on_contact(*ev, out);
        }
        self.scratch = scratch;
        for slot in self.tracks.iter_mut() {
            if let Some(t) = slot.take() {
                out.push(TouchEvent::Cancel { contact: t.contact });
            }
        }
        self.last_tap = None;
        self.wheel_acc = 0;
        self.hwheel_acc = 0;
        self.candidate = None;
        self.pair = None;
    }

    fn slot_of(&self, contact: u32) -> Option<usize> {
        self.tracks
            .iter()
            .position(|t| t.as_ref().is_some_and(|t| t.contact == contact))
    }

    fn track_mut(&mut self, contact: u32) -> Option<&mut Track> {
        self.tracks
            .iter_mut()
            .flatten()
            .find(|t| t.contact == contact)
    }

    fn on_contact(&mut self, ev: ContactEvent, out: &mut Vec<TouchEvent>) {
        match ev {
            ContactEvent::Down {
                contact,
                source,
                at,
                t_ms,
            } => self.down(contact, source, at, t_ms, out),
            ContactEvent::Move { contact, at, t_ms } => self.moved(contact, at, t_ms, out),
            ContactEvent::Reattach { contact, at, t_ms } => {
                if let Some(t) = self.slot_of(contact).and_then(|s| self.tracks.get_mut(s)) {
                    if let Some(t) = t.as_mut() {
                        t.lifted = None;
                    }
                }
                self.moved(contact, at, t_ms, out);
            }
            ContactEvent::Lift {
                contact,
                at,
                t_ms,
                velocity,
            } => {
                let (params, shapes) = (self.params, self.shapes);
                let deadline = self.pair.map(|p| p.deadline);
                let mut late = false;
                if let Some(Some(t)) = self.slot_of(contact).and_then(|s| self.tracks.get_mut(s)) {
                    Self::check_long_press(params, shapes, t, t_ms, out);
                    t.lifted = Some(LiftInfo { at, t_ms, velocity });
                    late = t.paired && deadline.is_some_and(|d| t_ms > d);
                }
                if late {
                    self.kill_pair();
                }
            }
            ContactEvent::End { contact } => {
                if let Some(t) = self
                    .slot_of(contact)
                    .and_then(|s| self.tracks.get_mut(s))
                    .and_then(|t| t.take())
                {
                    self.ended(t, out);
                }
            }
            ContactEvent::Cancel { contact } => {
                if let Some(slot) = self.slot_of(contact).and_then(|s| self.tracks.get_mut(s)) {
                    let paired = slot.is_some_and(|t| t.paired);
                    *slot = None;
                    out.push(TouchEvent::Cancel { contact });
                    if paired {
                        self.kill_pair();
                        self.close_pair_member(out);
                    }
                }
                if self.candidate.is_some_and(|c| c.contact == contact) {
                    self.candidate = None;
                }
            }
            ContactEvent::Wheel {
                at,
                delta,
                horizontal,
                ..
            } => {
                let acc = if horizontal {
                    &mut self.hwheel_acc
                } else {
                    &mut self.wheel_acc
                };
                if delta.signum() != 0 && delta.signum() == -acc.signum() {
                    *acc = 0;
                }
                *acc = acc.saturating_add(delta);
                let notches = *acc / WHEEL_DELTA;
                if notches != 0 {
                    *acc -= notches * WHEEL_DELTA;
                    let n = notches.saturating_mul(self.params.wheel_rows_per_notch);
                    out.push(if horizontal {
                        TouchEvent::HWheel { at, cols: n }
                    } else {
                        TouchEvent::Wheel { at, rows: n }
                    });
                }
            }
            ContactEvent::Secondary { at, .. } => out.push(TouchEvent::Secondary {
                at,
                by: SecondaryBy::RightClick,
            }),
        }
    }

    fn down(
        &mut self,
        contact: u32,
        source: Source,
        at: CanvasPt,
        t_ms: u64,
        out: &mut Vec<TouchEvent>,
    ) {
        self.flush_held_due(t_ms, out);
        if !self.tracks.iter().any(|t| t.is_none()) {
            return;
        }
        let partner = self.pairs_with(source, at, t_ms);
        if partner.is_none() {
            // An unrelated Down: a held tap can no longer pair; a pair
            // in progress has a third finger.
            self.flush_held(out);
            self.candidate = None;
            self.kill_pair();
        }
        let others = self.tracks.iter().flatten().count() > 0;
        for t in self.tracks.iter_mut().flatten() {
            t.multi = true;
        }
        if let Some(free) = self.tracks.iter_mut().find(|t| t.is_none()) {
            *free = Some(Track {
                contact,
                source,
                down_at: at,
                down_t: t_ms,
                last_at: at,
                phase: Phase::Pressed,
                lifted: None,
                multi: others,
                paired: partner.is_some(),
            });
        }
        out.push(TouchEvent::Down {
            contact,
            at,
            source,
        });
        if let Some(first) = partner {
            self.candidate = None;
            let mut pair = Pair {
                mid: CanvasPt::new((first.at.x + at.x) / 2.0, (first.at.y + at.y) / 2.0),
                deadline: first.down_t + TWO_FINGER_LIFT_MS,
                dead: false,
                open: 2,
            };
            if let Some(t) = self.track_mut(first.contact) {
                t.paired = true;
            } else if let Some(h) = self.held.take() {
                // The first finger already ended; it closes now.
                out.push(TouchEvent::Cancel {
                    contact: h.track.contact,
                });
                pair.open = 1;
            }
            self.pair = Some(pair);
        } else if !others
            && self.held.is_none()
            && self.shapes.two_finger_tap
            && source != Source::Mouse
        {
            self.candidate = Some(Candidate {
                contact,
                at,
                down_t: t_ms,
            });
        }
    }

    /// The candidate a Down at `at` / `t_ms` pairs with (R11a).
    fn pairs_with(&self, source: Source, at: CanvasPt, t_ms: u64) -> Option<Candidate> {
        if !self.shapes.two_finger_tap || source == Source::Mouse || self.pair.is_some() {
            return None;
        }
        let c = self.candidate?;
        if t_ms.saturating_sub(c.down_t) > TWO_FINGER_PAIR_MS || c.at.dist(at) > TWO_FINGER_PAIR_PX
        {
            return None;
        }
        let lifted_t = match self.held {
            Some(h) if h.track.contact == c.contact => Some(h.lift.t_ms),
            _ => {
                let t = self
                    .tracks
                    .iter()
                    .flatten()
                    .find(|t| t.contact == c.contact)?;
                if t.phase != Phase::Pressed {
                    return None;
                }
                t.lifted.map(|l| l.t_ms)
            }
        };
        if lifted_t.is_some_and(|l| t_ms.saturating_sub(l) > TWO_FINGER_GAP_MS) {
            return None;
        }
        Some(c)
    }

    fn kill_pair(&mut self) {
        if let Some(p) = self.pair.as_mut() {
            p.dead = true;
        }
    }

    /// One paired contact closed; the last close of a live pair is the
    /// Secondary.
    fn close_pair_member(&mut self, out: &mut Vec<TouchEvent>) {
        let Some(p) = self.pair.as_mut() else {
            return;
        };
        p.open = p.open.saturating_sub(1);
        if p.open > 0 {
            return;
        }
        let p = *p;
        self.pair = None;
        if !p.dead && self.shapes.two_finger_tap {
            out.push(TouchEvent::Secondary {
                at: p.mid,
                by: SecondaryBy::TwoFingerTap,
            });
        }
    }

    fn flush_held(&mut self, out: &mut Vec<TouchEvent>) {
        let Some(h) = self.held.take() else {
            return;
        };
        if self.candidate.is_some_and(|c| c.contact == h.track.contact) {
            self.candidate = None;
        }
        out.push(TouchEvent::Tap {
            contact: h.track.contact,
            at: h.track.down_at,
        });
        self.tapped(&h.track, h.lift, out);
    }

    fn flush_held_due(&mut self, now_ms: u64, out: &mut Vec<TouchEvent>) {
        if self.held.is_some_and(|h| now_ms >= h.due) {
            self.flush_held(out);
        }
    }

    /// When a candidate's Tap must wait for the pairing window: the time
    /// no second finger can pair any more, if its grace ends before that.
    fn hold_until(&self, t: &Track, lift: LiftInfo) -> Option<u64> {
        let c = self.candidate.filter(|c| c.contact == t.contact)?;
        if !self.shapes.two_finger_tap {
            return None;
        }
        let due = (c.down_t + TWO_FINGER_PAIR_MS).min(lift.t_ms + TWO_FINGER_GAP_MS);
        let grace = u64::from(self.params.grace().for_source(t.source));
        (lift.t_ms + grace < due).then_some(due)
    }

    fn check_long_press(
        params: GestureParams,
        shapes: ShapeSet,
        t: &mut Track,
        now_ms: u64,
        out: &mut Vec<TouchEvent>,
    ) {
        let due = now_ms.saturating_sub(t.down_t) >= u64::from(params.long_press_ms);
        if shapes.long_press && !t.paired && t.phase == Phase::Pressed && t.lifted.is_none() && due
        {
            t.phase = Phase::LongPressed;
            out.push(TouchEvent::LongPress {
                contact: t.contact,
                at: t.down_at,
            });
        }
    }

    fn moved(&mut self, contact: u32, at: CanvasPt, t_ms: u64, out: &mut Vec<TouchEvent>) {
        let (params, shapes) = (self.params, self.shapes);
        let Some(Some(t)) = self.slot_of(contact).and_then(|s| self.tracks.get_mut(s)) else {
            return;
        };
        Self::check_long_press(params, shapes, t, t_ms, out);
        let beyond = t.down_at.dist(at) > params.slop(t.source);
        if t.paired {
            t.last_at = at;
            if beyond {
                t.phase = Phase::Moved;
                self.kill_pair();
            }
            return;
        }
        match t.phase {
            Phase::Pressed if beyond => {
                if shapes.drag {
                    t.phase = Phase::Dragging;
                    out.push(TouchEvent::DragStart { contact, at });
                } else {
                    t.phase = Phase::Moved;
                }
            }
            Phase::Dragging => out.push(TouchEvent::Drag {
                contact,
                at,
                delta: (at.x - t.last_at.x, at.y - t.last_at.y),
            }),
            Phase::Pressed | Phase::LongPressed | Phase::Moved => {}
        }
        t.last_at = at;
        let left_tap_phase = t.phase != Phase::Pressed;
        if left_tap_phase && self.candidate.is_some_and(|c| c.contact == contact) {
            self.candidate = None;
        }
    }

    fn ended(&mut self, t: Track, out: &mut Vec<TouchEvent>) {
        if self.candidate.is_some_and(|c| c.contact == t.contact) && t.phase != Phase::Pressed {
            self.candidate = None;
        }
        if t.paired {
            out.push(TouchEvent::Cancel { contact: t.contact });
            self.close_pair_member(out);
            self.last_tap = None;
            return;
        }
        let Some(lift) = t.lifted else {
            return;
        };
        match t.phase {
            Phase::Pressed => {
                if let Some(due) = self.hold_until(&t, lift) {
                    self.held = Some(HeldTap {
                        track: t,
                        lift,
                        due,
                    });
                    return;
                }
                if self.candidate.is_some_and(|c| c.contact == t.contact) {
                    self.candidate = None;
                }
                out.push(TouchEvent::Tap {
                    contact: t.contact,
                    at: t.down_at,
                });
                self.tapped(&t, lift, out);
                return;
            }
            Phase::LongPressed => out.push(TouchEvent::Cancel { contact: t.contact }),
            Phase::Dragging => {
                out.push(TouchEvent::DragEnd {
                    contact: t.contact,
                    at: lift.at,
                    velocity: self.fling(lift.velocity),
                });
                self.swipe(&t, lift, out);
            }
            Phase::Moved => {
                if !self.swipe(&t, lift, out) {
                    out.push(TouchEvent::Cancel { contact: t.contact });
                }
            }
        }
        self.last_tap = None;
    }

    fn fling(&self, (vx, vy): (f32, f32)) -> (f32, f32) {
        let speed = (vx * vx + vy * vy).sqrt();
        if !speed.is_finite() || speed < self.params.fling_min {
            (0.0, 0.0)
        } else if speed > FLING_MAX_PX_S {
            let k = FLING_MAX_PX_S / speed;
            (vx * k, vy * k)
        } else {
            (vx, vy)
        }
    }

    /// Emit a Swipe when the contact's geometry is one; true when emitted.
    fn swipe(&self, t: &Track, lift: LiftInfo, out: &mut Vec<TouchEvent>) -> bool {
        if !self.shapes.swipe || t.multi || lift.t_ms.saturating_sub(t.down_t) > SWIPE_MAX_MS {
            return false;
        }
        let (dx, dy) = (lift.at.x - t.down_at.x, lift.at.y - t.down_at.y);
        let (major, minor) = if dx.abs() >= dy.abs() {
            (dx, dy)
        } else {
            (dy, dx)
        };
        if major.abs() < SWIPE_MIN_PX || minor.abs() >= major.abs() / 2.0 {
            return false;
        }
        let dir = match (dx.abs() >= dy.abs(), major < 0.0) {
            (true, true) => Direction::Left,
            (true, false) => Direction::Right,
            (false, true) => Direction::Up,
            (false, false) => Direction::Down,
        };
        out.push(TouchEvent::Swipe {
            contact: t.contact,
            start: t.down_at,
            dir,
        });
        true
    }

    fn tapped(&mut self, t: &Track, lift: LiftInfo, out: &mut Vec<TouchEvent>) {
        if !self.shapes.double_tap {
            self.last_tap = None;
            return;
        }
        let eligible = !t.multi && lift.t_ms.saturating_sub(t.down_t) <= GESTURE_HOLD_MAX_MS;
        if let Some(prev) = self.last_tap.take() {
            let after_grace = t.down_t >= prev.lift_t + u64::from(prev.grace_ms);
            let soon = t.down_t.saturating_sub(prev.lift_t) <= DOUBLE_TAP_MS;
            let near = prev.at.dist(t.down_at) <= DOUBLE_TAP_PX;
            if eligible && prev.eligible && after_grace && soon && near {
                out.push(TouchEvent::DoubleTap { at: prev.at });
                return;
            }
        }
        self.last_tap = Some(TapRecord {
            at: t.down_at,
            lift_t: lift.t_ms,
            grace_ms: self.params.grace().for_source(t.source),
            eligible,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::super::contacts::RawKind;
    use super::super::coords::{PresentMode, Rect};
    use super::*;

    fn map() -> CanvasMap {
        let r = Rect {
            left: 0,
            top: 0,
            right: 1280,
            bottom: 720,
        };
        let monitor = Rect {
            left: 0,
            top: 0,
            right: 2560,
            bottom: 1440,
        };
        CanvasMap::new(r, r, monitor, PresentMode::Linear).unwrap()
    }

    fn pt(x: f32, y: f32) -> CanvasPt {
        CanvasPt::new(x, y)
    }

    fn ev(source: Source, id: u32, kind: RawKind, x: i32, y: i32, t: u64) -> RawEvent {
        RawEvent {
            source,
            id,
            kind,
            client: (x, y),
            qpc_ms: t,
            activation: false,
        }
    }

    fn down(id: u32, x: i32, y: i32, t: u64) -> RawEvent {
        ev(Source::Touch, id, RawKind::Down, x, y, t)
    }
    fn mv(id: u32, x: i32, y: i32, t: u64) -> RawEvent {
        ev(Source::Touch, id, RawKind::Move, x, y, t)
    }
    fn up(id: u32, x: i32, y: i32, t: u64) -> RawEvent {
        ev(Source::Touch, id, RawKind::Up, x, y, t)
    }

    const DRAG: ShapeSet = ShapeSet {
        drag: true,
        long_press: false,
        swipe: false,
        double_tap: false,
        two_finger_tap: false,
    };
    const LONG: ShapeSet = ShapeSet {
        drag: false,
        long_press: true,
        swipe: false,
        double_tap: false,
        two_finger_tap: false,
    };
    const GAMEPLAY: ShapeSet = ShapeSet {
        drag: false,
        long_press: false,
        swipe: true,
        double_tap: true,
        two_finger_tap: false,
    };

    fn rec(shapes: ShapeSet) -> Recognizer {
        let mut r = Recognizer::new(GestureParams::default());
        r.set_shapes(shapes);
        r
    }

    /// Feed each event as its own batch, then tick at `then`.
    fn run(r: &mut Recognizer, evs: &[RawEvent], then: u64) -> Vec<TouchEvent> {
        let mut out = Vec::new();
        for e in evs {
            r.feed(std::slice::from_ref(e), &map(), &mut out);
        }
        r.tick(then, &mut out);
        out
    }

    fn without_downs(out: Vec<TouchEvent>) -> Vec<TouchEvent> {
        out.into_iter()
            .filter(|e| !matches!(e, TouchEvent::Down { .. }))
            .collect()
    }

    /// A straight horizontal stroke from `x0` to `x1` at `y0 → y1`, one move
    /// every 10 ms, lifting at `t_end`.
    fn stroke(
        id: u32,
        (x0, y0): (i32, i32),
        (x1, y1): (i32, i32),
        t0: u64,
        t_end: u64,
    ) -> Vec<RawEvent> {
        let steps = ((t_end - t0) / 10).max(1) as i32;
        let mut evs = vec![down(id, x0, y0, t0)];
        for i in 1..=steps {
            let x = x0 + (x1 - x0) * i / steps;
            let y = y0 + (y1 - y0) * i / steps;
            evs.push(mv(id, x, y, t0 + i as u64 * 10));
        }
        evs.push(up(id, x1, y1, t_end));
        evs
    }

    #[test]
    fn defaults_match_the_config_schema() {
        let p = GestureParams::default();
        assert_eq!(p.tap_slop, 20.0);
        assert_eq!(p.mouse_slop, 8.0);
        assert_eq!(p.long_press_ms, 500);
        assert_eq!(p.fling_min, 800.0);
        assert_eq!(p.grace_touch_ms, 150);
        assert_eq!(p.grace_mouse_ms, 0);
        assert!(!p.mouse_is_touchscreen);
        assert_eq!(p.wheel_rows_per_notch, 1);
        assert_eq!(p.slop(Source::Mouse), 8.0);
        let touchy = GestureParams {
            mouse_is_touchscreen: true,
            ..p
        };
        assert_eq!(touchy.slop(Source::Mouse), 20.0);
        assert_eq!(touchy.grace().for_source(Source::Mouse), 150);
    }

    #[test]
    fn a_tap_emits_when_the_grace_expires() {
        let mut r = rec(ShapeSet::TAP_ONLY);
        let out = run(
            &mut r,
            &[
                down(1, 100, 100, 0),
                mv(1, 115, 100, 40),
                up(1, 115, 100, 80),
            ],
            230,
        );
        assert_eq!(
            out,
            vec![TouchEvent::Down {
                contact: 1,
                at: pt(100.0, 100.0),
                source: Source::Touch
            }]
        );
        let mut out = Vec::new();
        r.tick(231, &mut out);
        assert_eq!(
            out,
            vec![TouchEvent::Tap {
                contact: 1,
                at: pt(100.0, 100.0)
            }]
        );
    }

    #[test]
    fn a_mouse_click_taps_at_once() {
        let mut r = rec(ShapeSet::TAP_ONLY);
        let out = run(
            &mut r,
            &[
                ev(Source::Mouse, 0, RawKind::Down, 640, 360, 0),
                ev(Source::Mouse, 0, RawKind::Up, 640, 360, 60),
            ],
            60,
        );
        assert!(matches!(out.last(), Some(TouchEvent::Tap { .. })));
    }

    #[test]
    fn long_press_fires_at_the_threshold_and_replaces_the_tap() {
        let mut r = rec(LONG);
        assert!(without_downs(run(&mut r, &[down(1, 100, 100, 0)], 499)).is_empty());
        let mut out = Vec::new();
        r.tick(500, &mut out);
        assert_eq!(
            out,
            vec![TouchEvent::LongPress {
                contact: 1,
                at: pt(100.0, 100.0)
            }]
        );
        let out = run(&mut r, &[up(1, 100, 100, 700)], 1000);
        assert_eq!(
            out,
            vec![TouchEvent::Cancel { contact: 1 }],
            "no tap after a long press, just the contact's close"
        );
    }

    #[test]
    fn long_press_is_not_emitted_unrequested_or_while_lifted() {
        let mut r = rec(ShapeSet::TAP_ONLY);
        let out = without_downs(run(
            &mut r,
            &[down(1, 100, 100, 0), up(1, 100, 100, 600)],
            800,
        ));
        assert!(matches!(out[..], [TouchEvent::Tap { .. }]), "{out:?}");

        let mut r = rec(LONG);
        let out = without_downs(run(
            &mut r,
            &[down(1, 100, 100, 0), up(1, 100, 100, 450)],
            520,
        ));
        assert!(out.is_empty(), "provisionally lifted: {out:?}");
        let mut out = Vec::new();
        r.tick(601, &mut out);
        assert!(matches!(out[..], [TouchEvent::Tap { .. }]), "{out:?}");
    }

    #[test]
    fn a_late_batch_still_sees_the_long_press() {
        // A stalled frame delivers the Down and an Up 600 ms later together.
        let mut r = rec(LONG);
        let mut out = Vec::new();
        r.feed(
            &[down(1, 100, 100, 0), up(1, 100, 100, 600)],
            &map(),
            &mut out,
        );
        r.tick(1000, &mut out);
        let out = without_downs(out);
        assert!(
            matches!(
                out[..],
                [TouchEvent::LongPress { .. }, TouchEvent::Cancel { .. }]
            ),
            "{out:?}"
        );
    }

    #[test]
    fn drag_starts_at_the_slop_exit_without_a_jump() {
        let mut r = rec(DRAG);
        let out = without_downs(run(
            &mut r,
            &[
                down(1, 100, 100, 0),
                mv(1, 110, 100, 10),
                mv(1, 130, 100, 20),
                mv(1, 140, 104, 30),
            ],
            30,
        ));
        assert_eq!(
            out,
            vec![
                TouchEvent::DragStart {
                    contact: 1,
                    at: pt(130.0, 100.0)
                },
                TouchEvent::Drag {
                    contact: 1,
                    at: pt(140.0, 104.0),
                    delta: (10.0, 4.0)
                },
            ]
        );
        let out = run(&mut r, &[up(1, 140, 104, 400)], 600);
        assert!(
            matches!(out[..], [TouchEvent::DragEnd { contact: 1, at, velocity: (0.0, 0.0) }] if at == pt(140.0, 104.0)),
            "{out:?}"
        );
    }

    #[test]
    fn moving_out_of_slop_is_never_a_tap() {
        let mut r = rec(ShapeSet::TAP_ONLY);
        let out = without_downs(run(
            &mut r,
            &[
                down(1, 100, 100, 0),
                mv(1, 150, 100, 20),
                up(1, 150, 100, 40),
            ],
            500,
        ));
        assert_eq!(out, vec![TouchEvent::Cancel { contact: 1 }]);
    }

    #[test]
    fn the_mouse_uses_its_own_slop_unless_it_is_a_touchscreen() {
        let mouse = |kind, x, t| ev(Source::Mouse, 0, kind, x, 100, t);
        let trace = [
            mouse(RawKind::Down, 100, 0),
            mouse(RawKind::Move, 110, 10),
            mouse(RawKind::Up, 110, 20),
        ];
        let mut r = rec(DRAG);
        let out = without_downs(run(&mut r, &trace, 20));
        assert!(matches!(out[0], TouchEvent::DragStart { .. }), "{out:?}");
        let mut r = Recognizer::new(GestureParams {
            mouse_is_touchscreen: true,
            ..GestureParams::default()
        });
        r.set_shapes(DRAG);
        let out = without_downs(run(&mut r, &trace, 500));
        assert!(matches!(out[..], [TouchEvent::Tap { .. }]), "{out:?}");
    }

    fn fling_velocity(px_per_10ms: i32) -> (f32, f32) {
        let mut r = rec(DRAG);
        let x1 = 100 + px_per_10ms * 8;
        let out = run(&mut r, &stroke(1, (100, 360), (x1, 360), 0, 80), 500);
        out.iter()
            .find_map(|e| match e {
                TouchEvent::DragEnd { velocity, .. } => Some(*velocity),
                _ => None,
            })
            .expect("DragEnd")
    }

    #[test]
    fn fling_threshold_and_cap() {
        let v = fling_velocity(10); // 1000 px/s
        assert!((v.0 - 1000.0).abs() < 1.0 && v.1 == 0.0, "{v:?}");
        assert_eq!(fling_velocity(5), (0.0, 0.0), "500 px/s is no fling");
        let v = fling_velocity(90); // 9000 px/s
        assert!((v.0 - FLING_MAX_PX_S).abs() < 1.0, "{v:?}");
    }

    fn swipes(out: &[TouchEvent]) -> Vec<Direction> {
        out.iter()
            .filter_map(|e| match e {
                TouchEvent::Swipe { dir, .. } => Some(*dir),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn swipe_geometry() {
        let mut r = rec(GAMEPLAY);
        let out = run(&mut r, &stroke(1, (800, 360), (400, 410), 0, 300), 600);
        assert_eq!(swipes(&out), vec![Direction::Left]);
        assert!(out
            .iter()
            .any(|e| matches!(e, TouchEvent::Swipe { start, .. } if *start == pt(800.0, 360.0))));
        assert!(!out
            .iter()
            .any(|e| matches!(e, TouchEvent::Tap { .. } | TouchEvent::DragEnd { .. })));

        let mut r = rec(GAMEPLAY);
        let out = run(&mut r, &stroke(1, (300, 360), (700, 360), 0, 200), 600);
        assert_eq!(swipes(&out), vec![Direction::Right]);

        let mut r = rec(GAMEPLAY);
        let out = run(&mut r, &stroke(1, (640, 600), (640, 200), 0, 200), 600);
        assert_eq!(swipes(&out), vec![Direction::Up]);

        // Too short, too much drift, too slow.
        for (to, t_end) in [((500, 360), 200), ((400, 560), 300), ((400, 360), 710)] {
            let mut r = rec(GAMEPLAY);
            let out = run(&mut r, &stroke(1, (800, 360), to, 0, t_end), 2000);
            assert!(swipes(&out).is_empty(), "to {to:?} by {t_end} ms: {out:?}");
        }
    }

    #[test]
    fn a_hold_then_swipe_never_fires() {
        let mut r = rec(GAMEPLAY);
        let mut evs = vec![down(1, 800, 360, 0), mv(1, 801, 360, 500)];
        evs.extend(
            stroke(1, (801, 360), (300, 360), 800, 1000)
                .into_iter()
                .skip(1),
        );
        let out = run(&mut r, &evs, 2000);
        assert!(swipes(&out).is_empty(), "{out:?}");
    }

    #[test]
    fn a_second_contact_disqualifies_the_swipe() {
        let mut r = rec(GAMEPLAY);
        let mut out = Vec::new();
        let mut evs = stroke(1, (800, 360), (400, 360), 0, 300);
        evs.insert(3, down(2, 200, 600, 25));
        for e in &evs {
            r.feed(std::slice::from_ref(e), &map(), &mut out);
        }
        r.tick(1000, &mut out);
        assert!(swipes(&out).is_empty(), "{out:?}");
    }

    #[test]
    fn swipes_are_emitted_only_when_requested() {
        let mut r = rec(DRAG);
        let out = run(&mut r, &stroke(1, (800, 360), (400, 360), 0, 300), 600);
        assert!(swipes(&out).is_empty());
        let mut r = rec(ShapeSet {
            swipe: true,
            ..DRAG
        });
        let out = without_downs(run(&mut r, &stroke(1, (800, 360), (400, 360), 0, 300), 600));
        let n = out.len();
        assert!(matches!(out[n - 2], TouchEvent::DragEnd { .. }), "{out:?}");
        assert!(matches!(
            out[n - 1],
            TouchEvent::Swipe {
                dir: Direction::Left,
                ..
            }
        ));
    }

    fn double_taps(out: &[TouchEvent]) -> Vec<CanvasPt> {
        out.iter()
            .filter_map(|e| match e {
                TouchEvent::DoubleTap { at } => Some(*at),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn double_tap_after_the_grace() {
        let mut r = rec(GAMEPLAY);
        let out = run(
            &mut r,
            &[
                down(1, 900, 300, 0),
                up(1, 900, 300, 80),
                down(2, 920, 310, 330),
                up(2, 920, 310, 400),
            ],
            551,
        );
        assert_eq!(double_taps(&out), vec![pt(900.0, 300.0)]);
        let taps = out
            .iter()
            .filter(|e| matches!(e, TouchEvent::Tap { .. }))
            .count();
        assert_eq!(taps, 2);
        assert!(matches!(out.last(), Some(TouchEvent::DoubleTap { .. })));
    }

    #[test]
    fn double_tap_limits() {
        // (second down x, second down t)
        for (x2, t2) in [(900, 481), (990, 330)] {
            let mut r = rec(GAMEPLAY);
            let out = run(
                &mut r,
                &[
                    down(1, 900, 300, 0),
                    up(1, 900, 300, 80),
                    down(2, x2, 300, t2),
                    up(2, x2, 300, t2 + 50),
                ],
                2000,
            );
            assert!(double_taps(&out).is_empty(), "x {x2}, t {t2}: {out:?}");
        }
        // A tap held over a second is not part of a gesture.
        let mut r = rec(GAMEPLAY);
        let out = run(
            &mut r,
            &[
                down(1, 900, 300, 0),
                up(1, 900, 300, 1100),
                down(2, 900, 300, 1300),
                up(2, 900, 300, 1350),
            ],
            2000,
        );
        assert!(double_taps(&out).is_empty(), "{out:?}");
    }

    #[test]
    fn ir_flutter_never_forms_a_double_tap() {
        // Re-attached flutter is one contact: one tap.
        let mut r = rec(GAMEPLAY);
        let out = run(
            &mut r,
            &[
                down(1, 900, 300, 0),
                up(1, 900, 300, 60),
                down(2, 905, 300, 100),
                up(2, 905, 300, 160),
            ],
            2000,
        );
        assert!(double_taps(&out).is_empty());
        assert_eq!(
            out.iter()
                .filter(|e| matches!(e, TouchEvent::Tap { .. }))
                .count(),
            1
        );
        // Flutter landing past the re-attach radius, inside the grace.
        let mut r = rec(GAMEPLAY);
        let out = run(
            &mut r,
            &[
                down(1, 900, 300, 0),
                up(1, 900, 300, 60),
                down(2, 950, 300, 100),
                up(2, 950, 300, 160),
            ],
            2000,
        );
        assert!(double_taps(&out).is_empty(), "{out:?}");
    }

    #[test]
    fn double_taps_need_a_request_and_do_not_chain() {
        let trace = [
            down(1, 900, 300, 0),
            up(1, 900, 300, 50),
            down(2, 900, 300, 300),
            up(2, 900, 300, 350),
            down(3, 900, 300, 600),
            up(3, 900, 300, 650),
        ];
        let mut r = rec(ShapeSet::TAP_ONLY);
        assert!(double_taps(&run(&mut r, &trace, 2000)).is_empty());
        let mut r = rec(GAMEPLAY);
        assert_eq!(double_taps(&run(&mut r, &trace, 2000)).len(), 1);
    }

    #[test]
    fn wheel_deltas_accumulate_per_notch() {
        let wheel = |delta, t| {
            ev(
                Source::Mouse,
                0,
                RawKind::Wheel {
                    delta,
                    horizontal: false,
                },
                640,
                360,
                t,
            )
        };
        let mut r = rec(ShapeSet::TAP_ONLY);
        let out = run(&mut r, &[wheel(40, 0), wheel(40, 10)], 10);
        assert!(out.is_empty());
        let out = run(&mut r, &[wheel(40, 20), wheel(-120, 30)], 30);
        assert_eq!(
            out,
            vec![
                TouchEvent::Wheel {
                    at: pt(640.0, 360.0),
                    rows: 1
                },
                TouchEvent::Wheel {
                    at: pt(640.0, 360.0),
                    rows: -1
                },
            ]
        );
        // A reversal drops the partial notch.
        let out = run(
            &mut r,
            &[wheel(100, 40), wheel(-60, 50), wheel(-60, 60)],
            60,
        );
        assert_eq!(out.len(), 1);
        assert!(matches!(out[0], TouchEvent::Wheel { rows: -1, .. }));
        let mut r = Recognizer::new(GestureParams {
            wheel_rows_per_notch: 3,
            ..GestureParams::default()
        });
        let out = run(&mut r, &[wheel(240, 0)], 0);
        assert!(matches!(out[..], [TouchEvent::Wheel { rows: 6, .. }]));
    }

    #[test]
    fn horizontal_wheel_accumulates_apart() {
        let wheel = |delta, horizontal, t| {
            ev(
                Source::Mouse,
                0,
                RawKind::Wheel { delta, horizontal },
                640,
                360,
                t,
            )
        };
        let mut r = rec(ShapeSet::TAP_ONLY);
        // 80 vertical + 80 horizontal: neither completes a notch.
        let out = run(&mut r, &[wheel(80, false, 0), wheel(80, true, 10)], 10);
        assert!(out.is_empty());
        let out = run(&mut r, &[wheel(40, true, 20), wheel(40, false, 30)], 30);
        assert_eq!(
            out,
            vec![
                TouchEvent::HWheel {
                    at: pt(640.0, 360.0),
                    cols: 1
                },
                TouchEvent::Wheel {
                    at: pt(640.0, 360.0),
                    rows: 1
                },
            ]
        );
        // A horizontal reversal drops only the horizontal partial notch.
        let out = run(
            &mut r,
            &[
                wheel(100, false, 40),
                wheel(100, true, 50),
                wheel(-120, true, 60),
                wheel(20, false, 70),
            ],
            70,
        );
        assert_eq!(
            out,
            vec![
                TouchEvent::HWheel {
                    at: pt(640.0, 360.0),
                    cols: -1
                },
                TouchEvent::Wheel {
                    at: pt(640.0, 360.0),
                    rows: 1
                },
            ]
        );
        assert_eq!(
            TouchEvent::HWheel {
                at: pt(0.0, 0.0),
                cols: 1
            }
            .contact(),
            None
        );
    }

    #[test]
    fn secondary_passes_through() {
        let mut r = rec(ShapeSet::TAP_ONLY);
        let out = run(
            &mut r,
            &[ev(Source::Mouse, 0, RawKind::Secondary, 64, 72, 0)],
            0,
        );
        assert_eq!(
            out,
            vec![TouchEvent::Secondary {
                at: pt(64.0, 72.0),
                by: SecondaryBy::RightClick
            }]
        );
    }

    #[test]
    fn cancel_all_ends_every_gesture() {
        let mut r = rec(DRAG);
        run(
            &mut r,
            &[
                down(1, 100, 100, 0),
                mv(1, 200, 100, 20),
                down(2, 900, 100, 30),
                up(2, 900, 100, 40),
            ],
            40,
        );
        let mut out = Vec::new();
        r.cancel_all(&mut out);
        assert_eq!(
            out,
            vec![
                TouchEvent::Cancel { contact: 1 },
                TouchEvent::Cancel { contact: 2 }
            ]
        );
        let out = run(&mut r, &[mv(1, 300, 100, 50), up(1, 300, 100, 60)], 2000);
        assert!(out.is_empty(), "{out:?}");
    }

    #[test]
    fn a_raw_cancel_is_forwarded() {
        let mut r = rec(DRAG);
        let out = run(
            &mut r,
            &[
                ev(Source::Mouse, 0, RawKind::Down, 100, 100, 0),
                ev(Source::Mouse, 0, RawKind::Cancel, 0, 0, 10),
            ],
            100,
        );
        assert_eq!(out.last(), Some(&TouchEvent::Cancel { contact: 1 }));
    }

    /// The events that close a contact (a claimer releases on them).
    fn finals(out: &[TouchEvent]) -> Vec<TouchEvent> {
        out.iter()
            .copied()
            .filter(|e| {
                matches!(
                    e,
                    TouchEvent::Tap { .. }
                        | TouchEvent::DragEnd { .. }
                        | TouchEvent::Swipe { .. }
                        | TouchEvent::Cancel { .. }
                )
            })
            .collect()
    }

    #[test]
    fn a_contact_that_ends_without_a_gesture_is_cancelled() {
        // Long-pressed, then lifted: the LongPress already acted.
        let mut r = rec(LONG);
        let out = run(&mut r, &[down(1, 100, 100, 0), up(1, 100, 100, 700)], 1000);
        assert_eq!(finals(&out), vec![TouchEvent::Cancel { contact: 1 }]);
        // Moved out of the slop with neither drag nor swipe requested.
        let mut r = rec(ShapeSet::TAP_ONLY);
        let out = run(
            &mut r,
            &[
                down(1, 100, 100, 0),
                mv(1, 150, 100, 20),
                up(1, 150, 100, 40),
            ],
            500,
        );
        assert_eq!(finals(&out), vec![TouchEvent::Cancel { contact: 1 }]);
        // Moved, swipe requested but the geometry is no swipe.
        let mut r = rec(GAMEPLAY);
        let out = run(
            &mut r,
            &[
                down(1, 100, 100, 0),
                mv(1, 150, 100, 20),
                up(1, 150, 100, 40),
            ],
            500,
        );
        assert_eq!(finals(&out), vec![TouchEvent::Cancel { contact: 1 }]);
    }

    // ── Two-finger tap (R11a) ────────────────────────────────────────

    const TWO: ShapeSet = ShapeSet {
        two_finger_tap: true,
        ..ShapeSet::TAP_ONLY
    };
    const SONG_SELECT: ShapeSet = ShapeSet {
        drag: true,
        long_press: true,
        two_finger_tap: true,
        ..ShapeSet::TAP_ONLY
    };

    fn secondaries(out: &[TouchEvent]) -> Vec<(CanvasPt, SecondaryBy)> {
        out.iter()
            .filter_map(|e| match e {
                TouchEvent::Secondary { at, by } => Some((*at, *by)),
                _ => None,
            })
            .collect()
    }

    fn count(out: &[TouchEvent], pred: impl Fn(&TouchEvent) -> bool) -> usize {
        out.iter().filter(|e| pred(e)).count()
    }

    fn taps(out: &[TouchEvent]) -> usize {
        count(out, |e| matches!(e, TouchEvent::Tap { .. }))
    }

    /// Two fingers: A at `a` down at 0, B at `b` down at `t2`; A lifts at
    /// `up_a`, B at `up_b`.
    fn two(a: (i32, i32), b: (i32, i32), t2: u64, up_a: u64, up_b: u64) -> Vec<RawEvent> {
        let mut evs = vec![
            down(1, a.0, a.1, 0),
            down(2, b.0, b.1, t2),
            up(1, a.0, a.1, up_a),
            up(2, b.0, b.1, up_b),
        ];
        evs.sort_by_key(|e| e.qpc_ms);
        evs
    }

    #[test]
    fn a_two_finger_tap_is_a_secondary_at_the_midpoint() {
        for shapes in [TWO, SONG_SELECT] {
            let mut r = rec(shapes);
            let out = run(&mut r, &two((500, 300), (700, 340), 30, 80, 100), 2000);
            assert_eq!(
                secondaries(&out),
                vec![(pt(600.0, 320.0), SecondaryBy::TwoFingerTap)],
                "{shapes:?}: {out:?}"
            );
            assert_eq!(
                finals(&out),
                vec![
                    TouchEvent::Cancel { contact: 1 },
                    TouchEvent::Cancel { contact: 2 }
                ],
                "both fingers close with a Cancel, no Tap: {out:?}"
            );
            assert!(matches!(out.last(), Some(TouchEvent::Secondary { .. })));
        }
    }

    #[test]
    fn the_secondary_waits_for_both_lift_graces() {
        let mut r = rec(TWO);
        let out = run(&mut r, &two((500, 300), (700, 300), 30, 80, 100), 250);
        assert!(secondaries(&out).is_empty(), "{out:?}");
        let mut out = Vec::new();
        r.tick(251, &mut out);
        assert_eq!(secondaries(&out).len(), 1, "{out:?}");
    }

    #[test]
    fn pairing_window_and_distance() {
        // Second finger too late, too far: ordinary contacts, the first taps.
        for (b, t2) in [((700, 300), 151), ((901, 300), 30)] {
            let mut r = rec(TWO);
            let out = run(&mut r, &two((500, 300), b, t2, 200, 220), 2000);
            assert!(secondaries(&out).is_empty(), "{b:?} at {t2}: {out:?}");
            assert_eq!(taps(&out), 2, "{b:?} at {t2}: {out:?}");
        }
        // Just inside both limits.
        let mut r = rec(TWO);
        let out = run(&mut r, &two((500, 300), (900, 300), 150, 200, 220), 2000);
        assert_eq!(secondaries(&out).len(), 1, "{out:?}");
    }

    #[test]
    fn movement_cancels_both_fingers() {
        for (shapes, who) in [(TWO, 1), (TWO, 2), (SONG_SELECT, 1), (SONG_SELECT, 2)] {
            let mut r = rec(shapes);
            let (x, y) = if who == 1 { (500, 300) } else { (700, 300) };
            let evs = [
                down(1, 500, 300, 0),
                down(2, 700, 300, 30),
                mv(who, x + 30, y, 60),
                up(1, 500, 300, 100),
                up(2, 700, 300, 110),
            ];
            let out = run(&mut r, &evs, 2000);
            assert!(secondaries(&out).is_empty(), "{out:?}");
            assert_eq!(taps(&out), 0, "{out:?}");
            assert_eq!(
                count(&out, |e| matches!(
                    e,
                    TouchEvent::DragStart { .. } | TouchEvent::Drag { .. }
                )),
                0,
                "{out:?}"
            );
            assert_eq!(finals(&out).len(), 2, "{out:?}");
        }
        // A wobble inside the slop still counts.
        let mut r = rec(TWO);
        let evs = [
            down(1, 500, 300, 0),
            down(2, 700, 300, 30),
            mv(2, 715, 300, 60),
            up(1, 500, 300, 100),
            up(2, 715, 300, 110),
        ];
        assert_eq!(secondaries(&run(&mut r, &evs, 2000)).len(), 1);
    }

    #[test]
    fn a_late_lift_cancels_both_fingers() {
        let mut r = rec(TWO);
        let out = run(&mut r, &two((500, 300), (700, 300), 30, 100, 501), 2000);
        assert!(secondaries(&out).is_empty(), "{out:?}");
        assert_eq!(taps(&out), 0, "{out:?}");
        assert_eq!(finals(&out).len(), 2, "{out:?}");
        let mut r = rec(TWO);
        let out = run(&mut r, &two((500, 300), (700, 300), 30, 500, 500), 2000);
        assert_eq!(secondaries(&out).len(), 1, "at the deadline still counts");
    }

    #[test]
    fn held_fingers_never_long_press() {
        let mut r = rec(SONG_SELECT);
        let out = run(&mut r, &two((500, 300), (700, 300), 30, 900, 900), 2000);
        assert_eq!(
            count(&out, |e| matches!(e, TouchEvent::LongPress { .. })),
            0,
            "{out:?}"
        );
        assert!(secondaries(&out).is_empty());
        assert_eq!(finals(&out).len(), 2, "{out:?}");
    }

    #[test]
    fn a_third_contact_cancels_the_pair() {
        let mut r = rec(TWO);
        let evs = [
            down(1, 500, 300, 0),
            down(2, 700, 300, 30),
            down(3, 600, 500, 60),
            up(1, 500, 300, 100),
            up(2, 700, 300, 110),
            up(3, 600, 500, 120),
        ];
        let out = run(&mut r, &evs, 2000);
        assert!(secondaries(&out).is_empty(), "{out:?}");
        assert_eq!(
            finals(&out),
            vec![
                TouchEvent::Cancel { contact: 1 },
                TouchEvent::Cancel { contact: 2 },
                TouchEvent::Tap {
                    contact: 3,
                    at: pt(600.0, 500.0)
                },
            ],
            "{out:?}"
        );
    }

    #[test]
    fn a_raw_cancel_cancels_the_pair() {
        let mut r = rec(TWO);
        let evs = [
            down(1, 500, 300, 0),
            down(2, 700, 300, 30),
            ev(Source::Touch, 1, RawKind::Cancel, 0, 0, 50),
            up(2, 700, 300, 100),
        ];
        let out = run(&mut r, &evs, 2000);
        assert!(secondaries(&out).is_empty(), "{out:?}");
        assert_eq!(finals(&out).len(), 2, "{out:?}");
    }

    #[test]
    fn two_finger_taps_need_a_request() {
        let mut r = rec(ShapeSet::TAP_ONLY);
        let out = run(&mut r, &two((500, 300), (700, 300), 30, 80, 100), 2000);
        assert!(secondaries(&out).is_empty(), "{out:?}");
        assert_eq!(taps(&out), 2, "ordinary contacts: {out:?}");
    }

    #[test]
    fn a_mouse_never_pairs() {
        let mut r = rec(TWO);
        let evs = [
            ev(Source::Mouse, 0, RawKind::Down, 500, 300, 0),
            down(2, 700, 300, 30),
            ev(Source::Mouse, 0, RawKind::Up, 500, 300, 80),
            up(2, 700, 300, 100),
        ];
        let out = run(&mut r, &evs, 2000);
        assert!(secondaries(&out).is_empty(), "{out:?}");
        assert_eq!(taps(&out), 2, "{out:?}");
        // A lone mouse click with the shape requested taps at once.
        let mut r = rec(TWO);
        let out = run(
            &mut r,
            &[
                ev(Source::Mouse, 0, RawKind::Down, 640, 360, 0),
                ev(Source::Mouse, 0, RawKind::Up, 640, 360, 40),
            ],
            40,
        );
        assert_eq!(taps(&out), 1, "{out:?}");
    }

    fn zero_grace(shapes: ShapeSet) -> Recognizer {
        let mut r = Recognizer::new(GestureParams {
            grace_touch_ms: 0,
            ..GestureParams::default()
        });
        r.set_shapes(shapes);
        r
    }

    #[test]
    fn zero_grace_holds_a_lone_tap_until_pairing_is_impossible() {
        // Requested: lift at 40 → held until min(0 + 150, 40 + 50) = 90.
        let mut r = zero_grace(TWO);
        let out = run(&mut r, &[down(1, 500, 300, 0), up(1, 500, 300, 40)], 89);
        assert_eq!(taps(&out), 0, "{out:?}");
        let mut out = Vec::new();
        r.tick(90, &mut out);
        assert_eq!(
            out,
            vec![TouchEvent::Tap {
                contact: 1,
                at: pt(500.0, 300.0)
            }]
        );
        // A long tap is never held (the window closed before the lift).
        let mut r = zero_grace(TWO);
        let out = run(&mut r, &[down(1, 500, 300, 0), up(1, 500, 300, 200)], 200);
        assert_eq!(taps(&out), 1, "{out:?}");
        // Not requested: at once.
        let mut r = zero_grace(ShapeSet::TAP_ONLY);
        let out = run(&mut r, &[down(1, 500, 300, 0), up(1, 500, 300, 40)], 40);
        assert_eq!(taps(&out), 1, "{out:?}");
    }

    #[test]
    fn zero_grace_pair_after_the_first_lift() {
        // The first finger lifts 20 ms before the second lands: still a pair.
        let mut r = zero_grace(TWO);
        let evs = [
            down(1, 500, 300, 0),
            up(1, 500, 300, 40),
            down(2, 700, 300, 60),
            up(2, 700, 300, 120),
        ];
        let out = run(&mut r, &evs, 2000);
        assert_eq!(secondaries(&out).len(), 1, "{out:?}");
        assert_eq!(taps(&out), 0, "{out:?}");
        assert_eq!(finals(&out).len(), 2, "{out:?}");
    }

    #[test]
    fn a_held_tap_is_flushed_before_an_unrelated_down() {
        let mut r = zero_grace(TWO);
        let evs = [
            down(1, 500, 300, 0),
            up(1, 500, 300, 40),
            down(2, 1000, 300, 60),
        ];
        let out = without_downs(run(&mut r, &evs, 60));
        assert_eq!(
            out,
            vec![TouchEvent::Tap {
                contact: 1,
                at: pt(500.0, 300.0)
            }]
        );
    }

    #[test]
    fn a_quick_one_finger_double_tap_is_not_a_two_finger_tap() {
        // Lift → next down 80 ms later (> the 50 ms flutter tolerance),
        // 100 px away (beyond re-attach), within the 150 ms window.
        for grace in [0, 150] {
            let mut r = Recognizer::new(GestureParams {
                grace_touch_ms: grace,
                ..GestureParams::default()
            });
            r.set_shapes(TWO);
            let evs = [
                down(1, 500, 300, 0),
                up(1, 500, 300, 40),
                down(2, 600, 300, 120),
                up(2, 600, 300, 170),
            ];
            let out = run(&mut r, &evs, 2000);
            assert!(secondaries(&out).is_empty(), "grace {grace}: {out:?}");
            assert_eq!(taps(&out), 2, "grace {grace}: {out:?}");
        }
    }

    #[test]
    fn cancel_all_closes_a_held_tap_and_a_pair() {
        let mut r = zero_grace(TWO);
        run(&mut r, &[down(1, 500, 300, 0), up(1, 500, 300, 40)], 40);
        let mut out = Vec::new();
        r.cancel_all(&mut out);
        assert_eq!(out, vec![TouchEvent::Cancel { contact: 1 }]);
        let mut out = Vec::new();
        r.tick(2000, &mut out);
        assert!(out.is_empty(), "{out:?}");

        let mut r = rec(TWO);
        run(&mut r, &[down(1, 500, 300, 0), down(2, 700, 300, 30)], 40);
        let mut out = Vec::new();
        r.cancel_all(&mut out);
        assert_eq!(finals(&out).len(), 2, "{out:?}");
        let out = run(&mut r, &[up(1, 500, 300, 80), up(2, 700, 300, 90)], 2000);
        assert!(out.is_empty(), "{out:?}");
    }

    #[test]
    fn a_pair_survives_a_fresh_pair_afterwards() {
        let mut r = rec(TWO);
        let mut evs = two((500, 300), (700, 300), 30, 80, 100);
        evs.extend([
            down(3, 500, 300, 1000),
            down(4, 700, 300, 1020),
            up(3, 500, 300, 1080),
            up(4, 700, 300, 1090),
        ]);
        let out = run(&mut r, &evs, 3000);
        assert_eq!(secondaries(&out).len(), 2, "{out:?}");
        assert_eq!(taps(&out), 0);
    }

    #[test]
    fn a_finger_that_already_dragged_does_not_pair() {
        let mut r = rec(SONG_SELECT);
        let evs = [
            down(1, 500, 300, 0),
            mv(1, 540, 300, 20),
            down(2, 700, 300, 40),
            up(1, 540, 300, 80),
            up(2, 700, 300, 100),
        ];
        let out = run(&mut r, &evs, 2000);
        assert!(secondaries(&out).is_empty(), "{out:?}");
        assert!(matches!(
            finals(&out)[..],
            [
                TouchEvent::DragEnd { contact: 1, .. },
                TouchEvent::Tap { contact: 2, .. }
            ]
        ));
    }

    #[test]
    fn a_right_click_is_marked_as_one() {
        let mut r = rec(TWO);
        let out = run(
            &mut r,
            &[ev(Source::Mouse, 0, RawKind::Secondary, 64, 72, 0)],
            0,
        );
        assert_eq!(
            secondaries(&out),
            vec![(pt(64.0, 72.0), SecondaryBy::RightClick)]
        );
    }

    #[test]
    fn every_contact_gets_exactly_one_closing_event() {
        let cases: [(ShapeSet, Vec<RawEvent>); 4] = [
            (
                ShapeSet::TAP_ONLY,
                vec![down(1, 100, 100, 0), up(1, 100, 100, 50)],
            ),
            (DRAG, stroke(1, (100, 300), (400, 300), 0, 200)),
            (GAMEPLAY, stroke(1, (100, 300), (600, 300), 0, 200)),
            (LONG, vec![down(1, 100, 100, 0), up(1, 100, 100, 900)]),
        ];
        for (shapes, trace) in cases {
            let mut r = rec(shapes);
            let out = run(&mut r, &trace, 5000);
            assert_eq!(finals(&out).len(), 1, "{shapes:?}: {out:?}");
        }
    }
}
