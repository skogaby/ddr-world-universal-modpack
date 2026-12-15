//! Menu-button pacing — the timing model behind `input_manager`'s
//! producer-agnostic menu presses (`request_menu_pulse` / `_hold` /
//! `_steps`, design R17/R40).
//!
//! One [`PlayerPacer`] per player holds a bounded FIFO of requests and is
//! advanced once per ark IO-dispatcher frame ([`PlayerPacer::frame`]); the
//! button it returns is OR'd into that frame's menu override. The rules
//! every synthesized press follows:
//!
//! - held for at least [`HOLD_FRAMES`] dispatcher frames and [`MIN_HOLD_MS`];
//! - a pulse is released before the next frame could take it to
//!   [`PULSE_LIMIT_MS`], so START never reads as the game's 500 ms long
//!   press (only an explicit `Hold` does that);
//! - a button is pressed again only after [`RELEASE_FRAMES`] released frames
//!   and [`MIN_RELEASE_MS`];
//! - two presses of one player start at least [`STEP_SPACING_MS`] apart;
//! - one button per player at a time, and never while another producer
//!   holds that button or its opposite (LEFT+RIGHT / UP+DOWN are dropped by
//!   the game's dispatcher) — except a [`MenuRequest::Combo`], which presses
//!   two non-opposite buttons on the same frame and releases them together
//!   (the e-amusement PIN cancel reads `rep START && trg RIGHT` on one poll:
//!   both edges must coincide).
//!
//! A [`Chord`] presses buttons of **both** players on one frame (the TEST
//! menu's panel check clears on P1 START + P2 START edges on one poll,
//! design R91): it waits until none of its buttons (or their opposites) is
//! held by anything else this frame or the last, then holds like a pulse.
//!
//! Pure and `crate::`-free (`scripts/validate_touch_controls.sh`).

use std::collections::VecDeque;

/// A menu button, in `input_manager`'s menu-byte order (Start, Up, Down,
/// Left, Right).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuButton {
    Start,
    Up,
    Down,
    Left,
    Right,
}

impl MenuButton {
    pub const ALL: [MenuButton; 5] = [
        MenuButton::Start,
        MenuButton::Up,
        MenuButton::Down,
        MenuButton::Left,
        MenuButton::Right,
    ];

    /// The index into `input_manager`'s per-button tables.
    pub fn index(self) -> usize {
        match self {
            MenuButton::Start => 0,
            MenuButton::Up => 1,
            MenuButton::Down => 2,
            MenuButton::Left => 3,
            MenuButton::Right => 4,
        }
    }

    /// Bit `1 << index()` of a held-button mask.
    pub fn bit(self) -> u8 {
        1 << self.index()
    }

    pub fn opposite(self) -> Option<MenuButton> {
        match self {
            MenuButton::Start => None,
            MenuButton::Up => Some(MenuButton::Down),
            MenuButton::Down => Some(MenuButton::Up),
            MenuButton::Left => Some(MenuButton::Right),
            MenuButton::Right => Some(MenuButton::Left),
        }
    }
}

/// One queued request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuRequest {
    /// A short press (a tap of the button).
    Pulse(MenuButton),
    /// A press held for at least `ms` (clamped to [`MAX_HOLD_MS`]).
    Hold(MenuButton, u32),
    /// `count` pulses, paced (clamped to [`MAX_STEPS`]).
    Steps(MenuButton, u32),
    /// Two different, non-opposite buttons pressed on the same frame and
    /// held like a pulse (refused otherwise).
    Combo(MenuButton, MenuButton),
}

/// Minimum dispatcher frames a press is held.
pub const HOLD_FRAMES: u32 = 3;
/// Minimum wall time a press is held (3 frames at 60 Hz; keeps the hold
/// readable when the dispatcher runs faster).
pub const MIN_HOLD_MS: u64 = 50;
/// A pulse is released at the first frame where holding it one more frame
/// would reach this (below the game's 500 ms long START).
pub const PULSE_LIMIT_MS: u64 = 450;
/// Released frames before the same button is pressed again.
pub const RELEASE_FRAMES: u32 = 3;
/// Released wall time before the same button is pressed again.
pub const MIN_RELEASE_MS: u64 = 50;
/// Minimum time between the starts of two presses of one player.
pub const STEP_SPACING_MS: u64 = 100;
pub const MAX_HOLD_MS: u32 = 3000;
pub const MAX_STEPS: u32 = 32;
/// Requests queued per player.
pub const QUEUE_CAP: usize = 16;

#[derive(Clone, Copy, Debug)]
struct Press {
    button: MenuButton,
    /// The second button of a combo.
    with: Option<MenuButton>,
    /// `None` = pulse.
    hold_ms: Option<u32>,
    since_ms: u64,
    /// Frames the press has been held, including this one.
    frames: u32,
}

#[derive(Clone, Copy, Debug)]
struct Released {
    /// Frames since release (saturating; `u32::MAX` = never pressed).
    frames: u32,
    at_ms: Option<u64>,
}

/// One player's request FIFO and press state.
#[derive(Debug)]
pub struct PlayerPacer {
    queue: VecDeque<MenuRequest>,
    press: Option<Press>,
    /// Steps still to press after the current one.
    run: Option<(MenuButton, u32)>,
    released: [Released; 5],
    last_press_ms: Option<u64>,
    last_frame_ms: Option<u64>,
}

impl Default for PlayerPacer {
    fn default() -> Self {
        Self::new()
    }
}

impl PlayerPacer {
    pub fn new() -> Self {
        Self {
            queue: VecDeque::new(),
            press: None,
            run: None,
            released: [Released {
                frames: u32::MAX,
                at_ms: None,
            }; 5],
            last_press_ms: None,
            last_frame_ms: None,
        }
    }

    /// Queue a request; false when the queue is full (the request is
    /// dropped). A zero-count `Steps` is accepted and does nothing.
    pub fn push(&mut self, req: MenuRequest) -> bool {
        let req = match req {
            MenuRequest::Combo(a, b) if a == b || a.opposite() == Some(b) => return false,
            MenuRequest::Steps(_, 0) => return true,
            MenuRequest::Steps(b, n) => MenuRequest::Steps(b, n.min(MAX_STEPS)),
            MenuRequest::Hold(b, ms) => MenuRequest::Hold(b, ms.min(MAX_HOLD_MS)),
            other => other,
        };
        if self.queue.len() >= QUEUE_CAP {
            return false;
        }
        self.queue.push_back(req);
        true
    }

    /// Drop every queued request and the rest of a step run. A press
    /// already down finishes its minimum hold and releases normally.
    pub fn clear(&mut self) {
        self.queue.clear();
        self.run = None;
    }

    /// Nothing held, running or queued.
    pub fn is_idle(&self) -> bool {
        self.press.is_none() && self.run.is_none() && self.queue.is_empty()
    }

    /// Requests waiting in the queue (a running step sequence not included).
    pub fn queued(&self) -> usize {
        self.queue.len()
    }

    /// The button held as of the last frame (a combo's first button).
    pub fn held(&self) -> Option<MenuButton> {
        self.press.map(|p| p.button)
    }

    /// Every button held as of the last frame ([`MenuButton::bit`] mask).
    pub fn held_mask(&self) -> u8 {
        self.press
            .map_or(0, |p| p.button.bit() | p.with.map_or(0, MenuButton::bit))
    }

    /// [`Self::frame`], returning every button to hold this frame as a
    /// [`MenuButton::bit`] mask (a combo holds two).
    pub fn frame_mask(&mut self, now_ms: u64, external: u8) -> u8 {
        self.frame(now_ms, external);
        self.held_mask()
    }

    /// Advance one dispatcher frame at `now_ms`; `external` is the held mask
    /// ([`MenuButton::bit`]) of other producers for this player. Returns the
    /// button to hold this frame.
    pub fn frame(&mut self, now_ms: u64, external: u8) -> Option<MenuButton> {
        let dt = self
            .last_frame_ms
            .map(|t| now_ms.saturating_sub(t))
            .unwrap_or(0);
        self.last_frame_ms = Some(now_ms);

        if let Some(mut p) = self.press {
            let elapsed = now_ms.saturating_sub(p.since_ms);
            let done = match p.hold_ms {
                None => {
                    (p.frames >= HOLD_FRAMES && elapsed >= MIN_HOLD_MS)
                        || elapsed.saturating_add(dt) >= PULSE_LIMIT_MS
                }
                Some(ms) => p.frames >= HOLD_FRAMES && elapsed >= ms as u64,
            };
            if done {
                self.press = None;
                for b in std::iter::once(p.button).chain(p.with) {
                    if let Some(r) = self.released.get_mut(b.index()) {
                        *r = Released {
                            frames: 0,
                            at_ms: Some(now_ms),
                        };
                    }
                }
            } else {
                p.frames += 1;
                self.press = Some(p);
            }
        }

        if self.press.is_none() {
            self.try_start(now_ms, external);
        }

        let held = self.held();
        let mask = self.held_mask();
        for b in MenuButton::ALL {
            if mask & b.bit() == 0 {
                if let Some(r) = self.released.get_mut(b.index()) {
                    r.frames = r.frames.saturating_add(1);
                }
            }
        }
        held
    }

    fn try_start(&mut self, now_ms: u64, external: u8) {
        let next = match (self.run, self.queue.front()) {
            (Some((b, _)), _) => (b, None, None),
            (None, Some(MenuRequest::Pulse(b))) => (*b, None, None),
            (None, Some(MenuRequest::Steps(b, _))) => (*b, None, None),
            (None, Some(MenuRequest::Hold(b, ms))) => (*b, Some(*ms), None),
            (None, Some(MenuRequest::Combo(a, b))) => (*a, None, Some(*b)),
            (None, None) => return,
        };
        let (button, hold_ms, with) = next;
        if !self.can_press(button, now_ms, external)
            || with.is_some_and(|w| !self.can_press(w, now_ms, external))
        {
            return;
        }
        match self.run {
            Some((b, remaining)) => {
                self.run = (remaining > 1).then_some((b, remaining - 1));
            }
            None => {
                if let Some(MenuRequest::Steps(b, n)) = self.queue.pop_front() {
                    self.run = (n > 1).then_some((b, n - 1));
                }
            } // (Pulse, Hold and Combo leave the queue with the pop above.)
        }
        self.press = Some(Press {
            button,
            with,
            hold_ms,
            since_ms: now_ms,
            frames: 1,
        });
        self.last_press_ms = Some(now_ms);
    }

    fn can_press(&self, button: MenuButton, now_ms: u64, external: u8) -> bool {
        if external & button.bit() != 0 {
            return false;
        }
        if let Some(op) = button.opposite() {
            if external & op.bit() != 0 {
                return false;
            }
        }
        if let Some(t) = self.last_press_ms {
            if now_ms.saturating_sub(t) < STEP_SPACING_MS {
                return false;
            }
        }
        let Some(r) = self.released.get(button.index()) else {
            return false;
        };
        if r.frames < RELEASE_FRAMES {
            return false;
        }
        r.at_ms
            .map(|t| now_ms.saturating_sub(t) >= MIN_RELEASE_MS)
            .unwrap_or(true)
    }
}

/// A chord gives up when it could not start within this long.
pub const CHORD_WAIT_MS: u64 = 500;

/// Buttons of both players pressed on the same frame and released together
/// (module doc). Advance once per dispatcher frame with [`Chord::frame`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chord {
    masks: [u8; 2],
    created_ms: u64,
    /// `(since_ms, frames)` once pressed.
    held: Option<(u64, u32)>,
    last_busy: [u8; 2],
    done: bool,
}

fn opposites(mask: u8) -> u8 {
    MenuButton::ALL
        .iter()
        .filter(|b| mask & b.bit() != 0)
        .filter_map(|b| b.opposite())
        .fold(0, |m, o| m | o.bit())
}

impl Chord {
    /// A chord of these per-player [`MenuButton::bit`] masks; `None` when it
    /// presses nothing, or one player's mask holds two opposites.
    pub fn new(masks: [u8; 2], now_ms: u64) -> Option<Self> {
        if masks.iter().all(|m| *m & 0x1f == 0) || masks.iter().any(|m| m & opposites(*m) != 0) {
            return None;
        }
        Some(Self {
            masks: [masks[0] & 0x1f, masks[1] & 0x1f],
            created_ms: now_ms,
            held: None,
            last_busy: [0; 2],
            done: false,
        })
    }

    /// The masks to hold this frame; `busy` = every other producer's held
    /// mask per player this frame.
    pub fn frame(&mut self, now_ms: u64, busy: [u8; 2]) -> [u8; 2] {
        if self.done {
            return [0; 2];
        }
        let out = match self.held {
            Some((since, frames)) => {
                if frames >= HOLD_FRAMES && now_ms.saturating_sub(since) >= MIN_HOLD_MS {
                    self.done = true;
                    [0; 2]
                } else {
                    self.held = Some((since, frames + 1));
                    self.masks
                }
            }
            None => {
                let blocked = self
                    .masks
                    .iter()
                    .zip(busy.iter().zip(self.last_busy.iter()))
                    .any(|(m, (b, l))| (b | l) & (m | opposites(*m)) != 0);
                if !blocked {
                    self.held = Some((now_ms, 1));
                    self.masks
                } else {
                    if now_ms.saturating_sub(self.created_ms) >= CHORD_WAIT_MS {
                        self.done = true;
                    }
                    [0; 2]
                }
            }
        };
        self.last_busy = busy;
        out
    }

    /// Pressed and released, or given up.
    pub fn is_done(&self) -> bool {
        self.done
    }

    /// Whether it ever went down (`false` after a give-up).
    pub fn pressed(&self) -> bool {
        self.held.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chord_presses_both_players_on_one_frame() {
        let s = MenuButton::Start.bit();
        assert!(Chord::new([0, 0], 0).is_none());
        assert!(Chord::new([MenuButton::Up.bit() | MenuButton::Down.bit(), 0], 0).is_none());
        let mut c = Chord::new([s, s], 0).unwrap();
        assert_eq!(c.frame(0, [0, 0]), [s, s]);
        assert_eq!(c.frame(16, [0, 0]), [s, s]);
        assert_eq!(c.frame(33, [0, 0]), [s, s]);
        assert!(!c.is_done());
        // Three frames and 50 ms held: released together.
        assert_eq!(c.frame(50, [0, 0]), [0, 0]);
        assert!(c.is_done() && c.pressed());
        assert_eq!(c.frame(66, [0, 0]), [0, 0]);
    }

    #[test]
    fn a_chord_waits_for_a_clean_edge_and_gives_up() {
        let s = MenuButton::Start.bit();
        let mut c = Chord::new([s, s], 0).unwrap();
        // P2 START held elsewhere this frame, then released: one more
        // released frame before both go down together.
        assert_eq!(c.frame(0, [0, s]), [0, 0]);
        assert_eq!(c.frame(16, [0, 0]), [0, 0]);
        assert_eq!(c.frame(33, [0, 0]), [s, s]);
        // An opposite held blocks too; never clean → gives up.
        let up = MenuButton::Up.bit();
        let mut c = Chord::new([MenuButton::Down.bit(), 0], 0).unwrap();
        for i in 0..40u64 {
            assert_eq!(c.frame(i * 16, [up, 0]), [0, 0]);
        }
        assert!(c.is_done() && !c.pressed());
        // Unrelated buttons held do not block.
        let mut c = Chord::new([s, s], 0).unwrap();
        assert_eq!(c.frame(0, [MenuButton::Left.bit(), 0]), [s, s]);
    }

    /// Frame `i`'s timestamp at `hz`.
    fn t(i: u64, hz: u64) -> u64 {
        i * 1000 / hz
    }

    /// Run `frames` frames at `hz`, returning the held button per frame.
    fn run(p: &mut PlayerPacer, frames: u64, hz: u64, external: u8) -> Vec<Option<MenuButton>> {
        (0..frames).map(|i| p.frame(t(i, hz), external)).collect()
    }

    /// (start frame, length) of each press of `b`.
    fn presses(trace: &[Option<MenuButton>], b: MenuButton) -> Vec<(usize, usize)> {
        let mut out = Vec::new();
        let mut start = None;
        for (i, h) in trace.iter().enumerate() {
            match (h == &Some(b), start) {
                (true, None) => start = Some(i),
                (false, Some(s)) => {
                    out.push((s, i - s));
                    start = None;
                }
                _ => {}
            }
        }
        if let Some(s) = start {
            out.push((s, trace.len() - s));
        }
        out
    }

    #[test]
    fn pulse_holds_three_frames_at_60hz() {
        let mut p = PlayerPacer::new();
        assert!(p.push(MenuRequest::Pulse(MenuButton::Start)));
        let trace = run(&mut p, 10, 60, 0);
        assert_eq!(presses(&trace, MenuButton::Start), vec![(0, 3)]);
        assert!(p.is_idle());
    }

    #[test]
    fn pulse_holds_at_least_50ms_at_144hz() {
        let mut p = PlayerPacer::new();
        p.push(MenuRequest::Pulse(MenuButton::Start));
        let trace = run(&mut p, 30, 144, 0);
        let ps = presses(&trace, MenuButton::Start);
        assert_eq!(ps.len(), 1);
        let (s, len) = ps[0];
        assert!(t((s + len) as u64, 144) - t(s as u64, 144) >= MIN_HOLD_MS);
        assert!(len >= HOLD_FRAMES as usize);
    }

    #[test]
    fn start_pulse_is_never_a_long_press_at_low_frame_rates() {
        for hz in [1, 2, 3, 5, 10, 30] {
            let mut p = PlayerPacer::new();
            p.push(MenuRequest::Pulse(MenuButton::Start));
            let trace = run(&mut p, 40, hz, 0);
            let ps = presses(&trace, MenuButton::Start);
            assert_eq!(ps.len(), 1, "hz {hz}");
            let (s, len) = ps[0];
            let held_ms = t((s + len) as u64, hz) - t(s as u64, hz);
            assert!(len >= 1, "hz {hz}");
            // At 1-2 Hz a single frame already exceeds 500 ms: the press is
            // released at the very next frame.
            if hz >= 3 {
                assert!(held_ms < 500, "hz {hz}: held {held_ms} ms");
            } else {
                assert_eq!(len, 1, "hz {hz}");
            }
        }
    }

    #[test]
    fn hold_lasts_its_duration() {
        let mut p = PlayerPacer::new();
        p.push(MenuRequest::Hold(MenuButton::Start, 700));
        let trace = run(&mut p, 80, 60, 0);
        let ps = presses(&trace, MenuButton::Start);
        assert_eq!(ps.len(), 1);
        let held_ms = t(ps[0].1 as u64, 60);
        assert!((700..=720).contains(&held_ms), "held {held_ms}");
    }

    #[test]
    fn steps_are_paced() {
        let mut p = PlayerPacer::new();
        p.push(MenuRequest::Steps(MenuButton::Down, 3));
        let trace = run(&mut p, 60, 60, 0);
        let ps = presses(&trace, MenuButton::Down);
        assert_eq!(ps.len(), 3);
        for w in ps.windows(2) {
            let (a, alen) = w[0];
            let (b, _) = w[1];
            assert!(t(b as u64, 60) - t(a as u64, 60) >= STEP_SPACING_MS);
            assert!(b - (a + alen) >= RELEASE_FRAMES as usize);
        }
        assert!(p.is_idle());
    }

    #[test]
    fn repress_of_same_button_waits_three_released_frames() {
        // The 100 ms spacing dominates at most rates, but the gap must also
        // be >= 3 released frames at any rate.
        for hz in [30u64, 60, 240] {
            let mut p = PlayerPacer::new();
            p.push(MenuRequest::Pulse(MenuButton::Start));
            p.push(MenuRequest::Pulse(MenuButton::Start));
            let trace = run(&mut p, 120, hz, 0);
            let ps = presses(&trace, MenuButton::Start);
            assert_eq!(ps.len(), 2, "hz {hz}");
            let gap = ps[1].0 - (ps[0].0 + ps[0].1);
            assert!(gap >= RELEASE_FRAMES as usize, "hz {hz}: gap {gap}");
        }
    }

    #[test]
    fn fifo_order_and_one_button_at_a_time() {
        let mut p = PlayerPacer::new();
        p.push(MenuRequest::Pulse(MenuButton::Left));
        p.push(MenuRequest::Pulse(MenuButton::Right));
        p.push(MenuRequest::Pulse(MenuButton::Start));
        let trace = run(&mut p, 60, 60, 0);
        let l = presses(&trace, MenuButton::Left);
        let r = presses(&trace, MenuButton::Right);
        let s = presses(&trace, MenuButton::Start);
        assert_eq!((l.len(), r.len(), s.len()), (1, 1, 1));
        assert!(l[0].0 < r[0].0 && r[0].0 < s[0].0);
        // Left and Right never overlap.
        assert!(l[0].0 + l[0].1 <= r[0].0);
    }

    #[test]
    fn opposite_held_externally_blocks_the_press() {
        let mut p = PlayerPacer::new();
        p.push(MenuRequest::Pulse(MenuButton::Right));
        let left = MenuButton::Left.bit();
        let blocked = run(&mut p, 20, 60, left);
        assert!(blocked.iter().all(|h| h.is_none()));
        // Once LEFT is released the press goes through.
        let mut held = Vec::new();
        for i in 20..40 {
            held.push(p.frame(t(i, 60), 0));
        }
        assert_eq!(presses(&held, MenuButton::Right).len(), 1);
    }

    #[test]
    fn same_button_held_externally_waits() {
        let mut p = PlayerPacer::new();
        p.push(MenuRequest::Pulse(MenuButton::Start));
        assert_eq!(p.frame(0, MenuButton::Start.bit()), None);
        assert_eq!(p.frame(16, 0), Some(MenuButton::Start));
    }

    #[test]
    fn queue_is_bounded() {
        let mut p = PlayerPacer::new();
        for _ in 0..QUEUE_CAP {
            assert!(p.push(MenuRequest::Pulse(MenuButton::Up)));
        }
        assert!(!p.push(MenuRequest::Pulse(MenuButton::Up)));
        assert_eq!(p.queued(), QUEUE_CAP);
    }

    #[test]
    fn clear_drops_queue_and_finishes_the_press_in_flight() {
        let mut p = PlayerPacer::new();
        p.push(MenuRequest::Steps(MenuButton::Down, 5));
        p.push(MenuRequest::Pulse(MenuButton::Start));
        assert_eq!(p.frame(0, 0), Some(MenuButton::Down));
        p.clear();
        let trace: Vec<_> = (1..30).map(|i| p.frame(t(i, 60), 0)).collect();
        // The press in flight completes its 3 frames, nothing else follows.
        assert_eq!(presses(&trace, MenuButton::Down), vec![(0, 2)]);
        assert!(presses(&trace, MenuButton::Start).is_empty());
        assert!(p.is_idle());
    }

    #[test]
    fn requests_are_clamped() {
        let mut p = PlayerPacer::new();
        assert!(p.push(MenuRequest::Steps(MenuButton::Up, 0)));
        assert!(p.is_idle());
        p.push(MenuRequest::Hold(MenuButton::Start, 60_000));
        let trace = run(&mut p, 400, 60, 0);
        let ps = presses(&trace, MenuButton::Start);
        assert_eq!(ps.len(), 1);
        assert!(t(ps[0].1 as u64, 60) <= MAX_HOLD_MS as u64 + 20);
    }

    #[test]
    fn combo_presses_both_on_the_same_frame() {
        let mut p = PlayerPacer::new();
        assert!(p.push(MenuRequest::Combo(MenuButton::Start, MenuButton::Right)));
        let both = MenuButton::Start.bit() | MenuButton::Right.bit();
        let masks: Vec<u8> = (0..10).map(|i| p.frame_mask(t(i, 60), 0)).collect();
        // Both edges on frame 0, both released together after the pulse.
        assert_eq!(&masks[..4], &[both, both, both, 0]);
        assert!(masks[3..].iter().all(|m| *m == 0));
        assert!(p.is_idle());
        // A later pulse of either button waits for its release spacing.
        p.push(MenuRequest::Pulse(MenuButton::Right));
        let next: Vec<u8> = (10..30).map(|i| p.frame_mask(t(i, 60), 0)).collect();
        assert!(next.iter().any(|m| *m == MenuButton::Right.bit()));
    }

    #[test]
    fn combo_refuses_opposites_and_waits_for_both() {
        let mut p = PlayerPacer::new();
        assert!(!p.push(MenuRequest::Combo(MenuButton::Left, MenuButton::Right)));
        assert!(!p.push(MenuRequest::Combo(MenuButton::Start, MenuButton::Start)));
        assert!(p.is_idle());
        // Another producer holding LEFT blocks the RIGHT half: nothing goes.
        p.push(MenuRequest::Combo(MenuButton::Start, MenuButton::Right));
        assert_eq!(p.frame_mask(0, MenuButton::Left.bit()), 0);
        assert_eq!(p.frame_mask(16, MenuButton::Left.bit()), 0);
        let both = MenuButton::Start.bit() | MenuButton::Right.bit();
        assert_eq!(p.frame_mask(33, 0), both);
    }

    #[test]
    fn buttons_map_to_menu_byte_order() {
        // input_manager's MENU_EDGE_OFFSETS / MENU_DIGEST_MASK rows = 0..=4.
        let idx: Vec<usize> = MenuButton::ALL.iter().map(|b| b.index()).collect();
        assert_eq!(idx, vec![0, 1, 2, 3, 4]);
        assert_eq!(MenuButton::Up.opposite(), Some(MenuButton::Down));
        assert_eq!(MenuButton::Start.opposite(), None);
    }
}
