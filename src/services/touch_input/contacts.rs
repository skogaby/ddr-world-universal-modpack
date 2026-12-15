//! Contacts: raw pointer / touch / mouse messages → continuous contacts
//! (`services::touch_input`).
//!
//! **One canonical source per finger.** On Windows 8+ one finger can arrive
//! three times: the `WM_POINTER*` message, a promoted `WM_TOUCH` (when the
//! window registered for it) and a promoted `WM_LBUTTON*` tagged with the
//! MI_WP signature in `GetMessageExtraInfo`. [`classify`] is the policy that
//! keeps exactly one: with the pointer API, `PT_TOUCH` / `PT_PEN` pointer
//! messages are the source (capture consumes them, so nothing is promoted)
//! and `WM_TOUCH` is ignored; without it (Windows 7) `WM_TOUCH` is the
//! source; a mouse message counts only without the MI_WP signature.
//!
//! **Contacts.** [`ContactTracker`] keys raw contacts by `(Source, raw id)`
//! (pointer ids, touch `dwID`s and the mouse never collide) and gives each a
//! tracker-wide contact id. At most [`MAX_CONTACTS`] are tracked; a Down
//! over capacity, in a letterbox bar ([`CanvasMap::map`] = `None`), flagged
//! as the click that activated the window, or repeating a live raw id is
//! dropped, and so are all later events of that raw contact.
//!
//! **Lift grace.** An Up is provisional ([`ContactEvent::Lift`]). A Down of
//! the same source within the grace and within [`REATTACH_PX`] of a lifted
//! contact re-attaches to it ([`ContactEvent::Reattach`]), so IR beam
//! flutter is one continuous contact; [`ContactEvent::End`] follows when the
//! grace expires (immediately for a zero grace). Grace expiry is judged
//! against each raw event's own timestamp before that event is handled, so
//! a frame's batch of events reads the same as if delivered one by one.
//!
//! Moves are clamped onto the canvas ([`CanvasMap::map_clamped`]), recorded
//! in a per-contact ring of the last [`RING_MS`] for the release velocity
//! (over the last [`VELOCITY_WINDOW_MS`]), and coalesced in the output: a
//! Move replaces the previous one when it is the last event emitted.
//!
//! All timestamps are QPC milliseconds, for raw events and `tick` alike.
//!
//! Pure and `crate::`-free; mounted by `scripts/validate_touch_controls.sh`.

use super::coords::{CanvasMap, CanvasPt};

/// Contacts tracked at once (live and provisionally lifted).
pub const MAX_CONTACTS: usize = 16;
/// How far from a lifted contact a Down still re-attaches to it.
pub const REATTACH_PX: f32 = 40.0;
/// The release velocity is measured over this much of the contact's end.
pub const VELOCITY_WINDOW_MS: u64 = 100;
/// History kept per contact.
pub const RING_MS: u64 = 120;
/// Samples closer together than this replace each other in the ring.
const RING_COALESCE_MS: u64 = 4;
const RING_LEN: usize = 32;

/// `GetMessageExtraInfo() & MI_WP_MASK == MI_WP_SIGNATURE` marks a mouse
/// message Windows synthesized from pen or touch input.
pub const MI_WP_SIGNATURE: u64 = 0xFF51_5700;
pub const MI_WP_MASK: u64 = 0xFFFF_FF00;

/// The device class a contact came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Touch,
    Pen,
    Mouse,
}

/// What a raw message reports.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RawKind {
    Down,
    Move,
    Up,
    Cancel,
    /// `WM_MOUSEWHEEL` / `WM_MOUSEHWHEEL` (`horizontal`) delta (120 per
    /// notch; trackpads send less). Vertical: positive = away from the
    /// user; horizontal: positive = right.
    Wheel {
        delta: i32,
        horizontal: bool,
    },
    /// Right button down + up.
    Secondary,
}

/// One classified window message, as capture queues it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RawEvent {
    pub source: Source,
    /// Pointer id, touch `dwID`, or 0 for the mouse.
    pub id: u32,
    pub kind: RawKind,
    /// Client-relative pixels.
    pub client: (i32, i32),
    pub qpc_ms: u64,
    /// A Down that activated the window (it was not the foreground window,
    /// or focus arrived < 250 ms ago): its whole contact is ignored.
    pub activation: bool,
}

/// `GetPointerType`'s answer for a pointer message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointerType {
    Touch,
    Pen,
    Mouse,
    Other,
}

/// The window message a raw event would come from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Delivery {
    /// `WM_POINTER*`.
    Pointer(PointerType),
    /// `WM_TOUCH`.
    WmTouch,
    /// `WM_LBUTTON*` / `WM_MOUSEMOVE` / wheel / right button, with
    /// `GetMessageExtraInfo()`.
    Mouse { extra_info: u64 },
}

/// The source policy: the [`Source`] a delivery becomes, or `None` when the
/// message must not produce a raw event. `pointer_api` = `GetPointerType`
/// resolved (Windows 8+).
pub fn classify(delivery: Delivery, pointer_api: bool) -> Option<Source> {
    match delivery {
        Delivery::Pointer(PointerType::Touch) if pointer_api => Some(Source::Touch),
        Delivery::Pointer(PointerType::Pen) if pointer_api => Some(Source::Pen),
        Delivery::Pointer(_) => None,
        Delivery::WmTouch => (!pointer_api).then_some(Source::Touch),
        Delivery::Mouse { extra_info } => {
            ((extra_info & MI_WP_MASK) != MI_WP_SIGNATURE).then_some(Source::Mouse)
        }
    }
}

/// Lift grace per source.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GraceParams {
    /// Touch and pen (`lift_grace_ms`).
    pub touch_ms: u32,
    /// Mouse (`mouse_lift_grace_ms`).
    pub mouse_ms: u32,
    /// The "mouse" is a touch frame in mouse mode: it uses `touch_ms`.
    pub mouse_is_touchscreen: bool,
}

impl GraceParams {
    pub fn for_source(&self, source: Source) -> u32 {
        match source {
            Source::Mouse if !self.mouse_is_touchscreen => self.mouse_ms,
            _ => self.touch_ms,
        }
    }
}

/// What the tracker reports, in order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ContactEvent {
    Down {
        contact: u32,
        source: Source,
        at: CanvasPt,
        t_ms: u64,
    },
    Move {
        contact: u32,
        at: CanvasPt,
        t_ms: u64,
    },
    /// Provisional Up; `velocity` in canvas px/s over the last 100 ms.
    Lift {
        contact: u32,
        at: CanvasPt,
        t_ms: u64,
        velocity: (f32, f32),
    },
    /// A Down within the grace re-attached to the lifted contact.
    Reattach {
        contact: u32,
        at: CanvasPt,
        t_ms: u64,
    },
    /// The lift is final (its grace expired).
    End {
        contact: u32,
    },
    Cancel {
        contact: u32,
    },
    Wheel {
        at: CanvasPt,
        delta: i32,
        horizontal: bool,
        source: Source,
    },
    Secondary {
        at: CanvasPt,
        source: Source,
    },
}

#[derive(Clone, Copy, Debug, Default)]
struct Sample {
    at: CanvasPt,
    t_ms: u64,
}

/// The last [`RING_MS`] of a contact's positions.
#[derive(Clone, Copy, Debug)]
struct Ring {
    samples: [Sample; RING_LEN],
    /// Index of the oldest sample.
    head: usize,
    len: usize,
}

impl Ring {
    fn new(at: CanvasPt, t_ms: u64) -> Self {
        let mut ring = Self {
            samples: [Sample::default(); RING_LEN],
            head: 0,
            len: 0,
        };
        ring.push(at, t_ms);
        ring
    }

    fn get(&self, i: usize) -> Option<Sample> {
        (i < self.len)
            .then(|| self.samples.get((self.head + i) % RING_LEN).copied())
            .flatten()
    }

    fn push(&mut self, at: CanvasPt, t_ms: u64) {
        let sample = Sample { at, t_ms };
        if let Some(last) = self.len.checked_sub(1).and_then(|i| self.get(i)) {
            if t_ms.saturating_sub(last.t_ms) < RING_COALESCE_MS {
                let slot = (self.head + self.len - 1) % RING_LEN;
                if let Some(s) = self.samples.get_mut(slot) {
                    *s = sample;
                }
                return;
            }
        }
        if self.len == RING_LEN {
            self.head = (self.head + 1) % RING_LEN;
            self.len -= 1;
        }
        let slot = (self.head + self.len) % RING_LEN;
        if let Some(s) = self.samples.get_mut(slot) {
            *s = sample;
        }
        self.len += 1;
        while self.len > 1 {
            match self.get(0) {
                Some(oldest) if t_ms.saturating_sub(oldest.t_ms) > RING_MS => {
                    self.head = (self.head + 1) % RING_LEN;
                    self.len -= 1;
                }
                _ => break,
            }
        }
    }

    /// Velocity in px/s from the oldest sample within the window to the last.
    fn velocity(&self) -> (f32, f32) {
        let Some(last) = self.len.checked_sub(1).and_then(|i| self.get(i)) else {
            return (0.0, 0.0);
        };
        let from = (0..self.len)
            .filter_map(|i| self.get(i))
            .find(|s| last.t_ms.saturating_sub(s.t_ms) <= VELOCITY_WINDOW_MS);
        match from {
            Some(first) if last.t_ms > first.t_ms => {
                let dt = (last.t_ms - first.t_ms) as f32 / 1000.0;
                ((last.at.x - first.at.x) / dt, (last.at.y - first.at.y) / dt)
            }
            _ => (0.0, 0.0),
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Lifted {
    at: CanvasPt,
    t_ms: u64,
}

#[derive(Clone, Copy, Debug)]
struct Contact {
    contact: u32,
    source: Source,
    raw_id: u32,
    /// `Some` while provisionally lifted.
    lifted: Option<Lifted>,
    ring: Ring,
}

/// Raw events → contacts (see the module doc).
pub struct ContactTracker {
    slots: [Option<Contact>; MAX_CONTACTS],
    grace: GraceParams,
    next_id: u32,
}

impl ContactTracker {
    pub fn new(grace: GraceParams) -> Self {
        Self {
            slots: [None; MAX_CONTACTS],
            grace,
            next_id: 1,
        }
    }

    pub fn set_grace(&mut self, grace: GraceParams) {
        self.grace = grace;
    }

    /// Contacts tracked (live and lifted).
    pub fn len(&self) -> usize {
        self.slots.iter().flatten().count()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Handle one raw event; appends what it produced to `out`.
    pub fn feed(&mut self, ev: &RawEvent, map: &CanvasMap, out: &mut Vec<ContactEvent>) {
        self.expire(ev.qpc_ms, out);
        match ev.kind {
            RawKind::Down => self.down(ev, map, out),
            RawKind::Move => {
                if let Some(c) = self.live_mut(ev.source, ev.id) {
                    let at = map.map_clamped(ev.client);
                    c.ring.push(at, ev.qpc_ms);
                    let contact = c.contact;
                    let mv = ContactEvent::Move {
                        contact,
                        at,
                        t_ms: ev.qpc_ms,
                    };
                    let coalesce = matches!(out.last(),
                        Some(ContactEvent::Move { contact: c, .. }) if *c == contact);
                    match out.last_mut() {
                        Some(last) if coalesce => *last = mv,
                        _ => out.push(mv),
                    }
                }
            }
            RawKind::Up => {
                let grace = self.grace;
                let Some(slot) = self.live_slot(ev.source, ev.id) else {
                    return;
                };
                let Some(c) = self.slots.get_mut(slot).and_then(|s| s.as_mut()) else {
                    return;
                };
                let at = map.map_clamped(ev.client);
                c.ring.push(at, ev.qpc_ms);
                c.lifted = Some(Lifted {
                    at,
                    t_ms: ev.qpc_ms,
                });
                let contact = c.contact;
                out.push(ContactEvent::Lift {
                    contact,
                    at,
                    t_ms: ev.qpc_ms,
                    velocity: c.ring.velocity(),
                });
                if grace.for_source(c.source) == 0 {
                    if let Some(s) = self.slots.get_mut(slot) {
                        *s = None;
                    }
                    out.push(ContactEvent::End { contact });
                }
            }
            RawKind::Cancel => {
                if let Some(slot) = self.live_slot(ev.source, ev.id) {
                    if let Some(c) = self.slots.get_mut(slot).and_then(|s| s.take()) {
                        out.push(ContactEvent::Cancel { contact: c.contact });
                    }
                }
            }
            RawKind::Wheel { delta, horizontal } => {
                if let Some(at) = map.map(ev.client) {
                    out.push(ContactEvent::Wheel {
                        at,
                        delta,
                        horizontal,
                        source: ev.source,
                    });
                }
            }
            RawKind::Secondary => {
                if let Some(at) = map.map(ev.client) {
                    out.push(ContactEvent::Secondary {
                        at,
                        source: ev.source,
                    });
                }
            }
        }
    }

    /// End every lifted contact whose grace has run out by `now_ms`.
    pub fn tick(&mut self, now_ms: u64, out: &mut Vec<ContactEvent>) {
        self.expire(now_ms, out);
    }

    /// Cancel every contact, live or lifted. Raw contacts still down stay
    /// unknown, so their later events are dropped.
    pub fn cancel_all(&mut self, out: &mut Vec<ContactEvent>) {
        for slot in self.slots.iter_mut() {
            if let Some(c) = slot.take() {
                out.push(ContactEvent::Cancel { contact: c.contact });
            }
        }
    }

    fn down(&mut self, ev: &RawEvent, map: &CanvasMap, out: &mut Vec<ContactEvent>) {
        if ev.activation || self.live_slot(ev.source, ev.id).is_some() {
            return;
        }
        let Some(at) = map.map(ev.client) else {
            return;
        };
        let grace = u64::from(self.grace.for_source(ev.source));
        let reattach = self
            .slots
            .iter_mut()
            .flatten()
            .filter(|c| c.source == ev.source)
            .filter_map(|c| {
                let l = c.lifted?;
                let near = l.at.dist(at);
                (ev.qpc_ms.saturating_sub(l.t_ms) <= grace && near <= REATTACH_PX)
                    .then_some((near, c))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, c)) = reattach {
            c.raw_id = ev.id;
            c.lifted = None;
            c.ring.push(at, ev.qpc_ms);
            out.push(ContactEvent::Reattach {
                contact: c.contact,
                at,
                t_ms: ev.qpc_ms,
            });
            return;
        }
        let Some(free) = self.slots.iter_mut().find(|s| s.is_none()) else {
            return;
        };
        let contact = self.next_id;
        self.next_id = self.next_id.wrapping_add(1).max(1);
        *free = Some(Contact {
            contact,
            source: ev.source,
            raw_id: ev.id,
            lifted: None,
            ring: Ring::new(at, ev.qpc_ms),
        });
        out.push(ContactEvent::Down {
            contact,
            source: ev.source,
            at,
            t_ms: ev.qpc_ms,
        });
    }

    fn expire(&mut self, now_ms: u64, out: &mut Vec<ContactEvent>) {
        let grace = self.grace;
        for slot in self.slots.iter_mut() {
            let expired = slot.as_ref().is_some_and(|c| {
                c.lifted.is_some_and(|l| {
                    now_ms.saturating_sub(l.t_ms) > u64::from(grace.for_source(c.source))
                })
            });
            if expired {
                if let Some(c) = slot.take() {
                    out.push(ContactEvent::End { contact: c.contact });
                }
            }
        }
    }

    fn live_slot(&self, source: Source, raw_id: u32) -> Option<usize> {
        self.slots.iter().position(|s| {
            s.as_ref()
                .is_some_and(|c| c.source == source && c.raw_id == raw_id && c.lifted.is_none())
        })
    }

    fn live_mut(&mut self, source: Source, raw_id: u32) -> Option<&mut Contact> {
        let slot = self.live_slot(source, raw_id)?;
        self.slots.get_mut(slot).and_then(|s| s.as_mut())
    }
}

#[cfg(test)]
mod tests {
    use super::super::coords::{PresentMode, Rect};
    use super::*;

    const GRACE: GraceParams = GraceParams {
        touch_ms: 150,
        mouse_ms: 0,
        mouse_is_touchscreen: false,
    };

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

    fn letterbox_map() -> CanvasMap {
        // 1280×960: s = 1, bars of 120 px.
        let r = Rect {
            left: 0,
            top: 0,
            right: 1280,
            bottom: 960,
        };
        let monitor = Rect {
            left: 0,
            top: 0,
            right: 2560,
            bottom: 1440,
        };
        CanvasMap::new(r, r, monitor, PresentMode::SdLetterbox).unwrap()
    }

    fn raw(source: Source, id: u32, kind: RawKind, x: i32, y: i32, t: u64) -> RawEvent {
        RawEvent {
            source,
            id,
            kind,
            client: (x, y),
            qpc_ms: t,
            activation: false,
        }
    }

    fn touch(id: u32, kind: RawKind, x: i32, y: i32, t: u64) -> RawEvent {
        raw(Source::Touch, id, kind, x, y, t)
    }

    fn run(tr: &mut ContactTracker, evs: &[RawEvent]) -> Vec<ContactEvent> {
        let mut out = Vec::new();
        for ev in evs {
            tr.feed(ev, &map(), &mut out);
        }
        out
    }

    fn tick(tr: &mut ContactTracker, now: u64) -> Vec<ContactEvent> {
        let mut out = Vec::new();
        tr.tick(now, &mut out);
        out
    }

    fn downs(out: &[ContactEvent]) -> usize {
        out.iter()
            .filter(|e| matches!(e, ContactEvent::Down { .. }))
            .count()
    }

    #[test]
    fn ir_flutter_reattaches_to_the_same_contact() {
        let mut tr = ContactTracker::new(GRACE);
        let out = run(
            &mut tr,
            &[
                touch(1, RawKind::Down, 100, 100, 0),
                touch(1, RawKind::Up, 100, 100, 100),
                touch(2, RawKind::Down, 110, 100, 160),
            ],
        );
        let c = match out[0] {
            ContactEvent::Down { contact, .. } => contact,
            ref e => panic!("expected Down, got {e:?}"),
        };
        assert!(matches!(out[1], ContactEvent::Lift { contact, .. } if contact == c));
        assert!(matches!(out[2], ContactEvent::Reattach { contact, .. } if contact == c));
        assert_eq!(out.len(), 3);
        // The re-attached contact continues under its new raw id.
        let out = run(
            &mut tr,
            &[
                touch(2, RawKind::Move, 120, 100, 200),
                touch(2, RawKind::Up, 120, 100, 300),
            ],
        );
        assert!(matches!(out[0], ContactEvent::Move { contact, .. } if contact == c));
        assert!(matches!(out[1], ContactEvent::Lift { contact, .. } if contact == c));
        assert!(
            tick(&mut tr, 450).is_empty(),
            "grace runs from the last lift"
        );
        let out = tick(&mut tr, 451);
        assert_eq!(out, vec![ContactEvent::End { contact: c }]);
        assert_eq!(tr.len(), 0);
    }

    #[test]
    fn a_far_or_late_down_is_a_new_contact() {
        let mut tr = ContactTracker::new(GRACE);
        let out = run(
            &mut tr,
            &[
                touch(1, RawKind::Down, 100, 100, 0),
                touch(1, RawKind::Up, 100, 100, 100),
                touch(2, RawKind::Down, 160, 100, 160),
            ],
        );
        assert_eq!(downs(&out), 2, "60 px away is not flutter");
        let mut tr = ContactTracker::new(GRACE);
        let out = run(
            &mut tr,
            &[
                touch(1, RawKind::Down, 100, 100, 0),
                touch(1, RawKind::Up, 100, 100, 100),
                touch(2, RawKind::Down, 100, 100, 251),
            ],
        );
        // The first contact's grace expired before the second landed.
        assert!(matches!(out[2], ContactEvent::End { .. }));
        assert!(matches!(out[3], ContactEvent::Down { .. }));
    }

    #[test]
    fn grace_is_per_source() {
        let mut tr = ContactTracker::new(GRACE);
        let out = run(
            &mut tr,
            &[
                raw(Source::Mouse, 0, RawKind::Down, 100, 100, 0),
                raw(Source::Mouse, 0, RawKind::Up, 100, 100, 50),
            ],
        );
        assert!(matches!(out[1], ContactEvent::Lift { .. }));
        assert!(
            matches!(out[2], ContactEvent::End { .. }),
            "mouse grace 0 ends at once"
        );
        let mut tr = ContactTracker::new(GraceParams {
            mouse_is_touchscreen: true,
            ..GRACE
        });
        let out = run(
            &mut tr,
            &[
                raw(Source::Mouse, 0, RawKind::Down, 100, 100, 0),
                raw(Source::Mouse, 0, RawKind::Up, 100, 100, 50),
                raw(Source::Mouse, 0, RawKind::Down, 100, 100, 120),
            ],
        );
        assert!(
            matches!(out[2], ContactEvent::Reattach { .. }),
            "a touchscreen mouse uses the touch grace"
        );
        assert_eq!(GRACE.for_source(Source::Pen), 150);
    }

    #[test]
    fn the_activation_click_is_ignored_whole() {
        let mut tr = ContactTracker::new(GRACE);
        let mut down = raw(Source::Mouse, 0, RawKind::Down, 100, 100, 0);
        down.activation = true;
        let out = run(
            &mut tr,
            &[
                down,
                raw(Source::Mouse, 0, RawKind::Move, 200, 100, 20),
                raw(Source::Mouse, 0, RawKind::Up, 200, 100, 40),
            ],
        );
        assert!(out.is_empty());
        let out = run(
            &mut tr,
            &[raw(Source::Mouse, 0, RawKind::Down, 100, 100, 500)],
        );
        assert_eq!(downs(&out), 1, "the next click works");
    }

    #[test]
    fn bars_reject_new_contacts_and_clamp_drags() {
        let mut tr = ContactTracker::new(GRACE);
        let m = letterbox_map();
        let mut out = Vec::new();
        tr.feed(&touch(1, RawKind::Down, 640, 60, 0), &m, &mut out);
        tr.feed(&touch(1, RawKind::Up, 640, 60, 50), &m, &mut out);
        assert!(out.is_empty(), "a contact never starts in a bar");
        tr.feed(&touch(2, RawKind::Down, 640, 300, 100), &m, &mut out);
        tr.feed(&touch(2, RawKind::Move, 640, 30, 120), &m, &mut out);
        assert_eq!(downs(&out), 1);
        match out[1] {
            ContactEvent::Move { at, .. } => assert_eq!(at, CanvasPt::new(640.0, 0.0)),
            ref e => panic!("expected Move, got {e:?}"),
        }
    }

    #[test]
    fn triple_delivery_yields_one_contact_under_the_source_policy() {
        // One finger on Win8+: the pointer message, the promoted WM_TOUCH and
        // the promoted WM_LBUTTON (MI_WP signature, touch bit set).
        let deliveries = [
            (Delivery::Pointer(PointerType::Touch), 7),
            (Delivery::WmTouch, 3),
            (
                Delivery::Mouse {
                    extra_info: 0xFF51_5780,
                },
                0,
            ),
        ];
        for pointer_api in [true, false] {
            let mut tr = ContactTracker::new(GRACE);
            let mut out = Vec::new();
            for (step, kind) in [RawKind::Down, RawKind::Move, RawKind::Up]
                .into_iter()
                .enumerate()
            {
                for (delivery, id) in deliveries {
                    if !pointer_api && matches!(delivery, Delivery::Pointer(_)) {
                        continue; // Win7 has no pointer messages
                    }
                    if let Some(source) = classify(delivery, pointer_api) {
                        let ev = raw(source, id, kind, 100 + step as i32, 100, step as u64 * 10);
                        tr.feed(&ev, &map(), &mut out);
                    }
                }
            }
            assert_eq!(downs(&out), 1, "pointer_api = {pointer_api}");
        }
    }

    #[test]
    fn the_source_policy_table() {
        assert_eq!(
            classify(Delivery::Pointer(PointerType::Touch), true),
            Some(Source::Touch)
        );
        assert_eq!(
            classify(Delivery::Pointer(PointerType::Pen), true),
            Some(Source::Pen)
        );
        assert_eq!(classify(Delivery::Pointer(PointerType::Mouse), true), None);
        assert_eq!(classify(Delivery::Pointer(PointerType::Other), true), None);
        assert_eq!(classify(Delivery::WmTouch, true), None);
        assert_eq!(classify(Delivery::WmTouch, false), Some(Source::Touch));
        let plain = Delivery::Mouse { extra_info: 0 };
        assert_eq!(classify(plain, true), Some(Source::Mouse));
        assert_eq!(classify(plain, false), Some(Source::Mouse));
        let pen = Delivery::Mouse {
            extra_info: 0xFF51_5700,
        };
        assert_eq!(classify(pen, true), None);
        // GetMessageExtraInfo is an LPARAM: high bits must not matter.
        let wide = Delivery::Mouse {
            extra_info: 0xFFFF_FFFF_FF51_5701,
        };
        assert_eq!(classify(wide, false), None);
    }

    #[test]
    fn raw_ids_do_not_collide_across_sources() {
        let mut tr = ContactTracker::new(GRACE);
        let out = run(
            &mut tr,
            &[
                touch(1, RawKind::Down, 100, 100, 0),
                raw(Source::Mouse, 1, RawKind::Down, 900, 100, 0),
                raw(Source::Pen, 1, RawKind::Down, 500, 500, 0),
            ],
        );
        assert_eq!(downs(&out), 3);
        let out = run(&mut tr, &[touch(1, RawKind::Down, 100, 100, 5)]);
        assert!(
            out.is_empty(),
            "a duplicate Down for a live raw id is dropped"
        );
    }

    #[test]
    fn at_most_sixteen_contacts() {
        let mut tr = ContactTracker::new(GRACE);
        let evs: Vec<_> = (0..20)
            .map(|i| touch(i, RawKind::Down, 20 + i as i32 * 60, 100, 0))
            .collect();
        let out = run(&mut tr, &evs);
        assert_eq!(downs(&out), MAX_CONTACTS);
        // The overflow contacts' later events are dropped too.
        let out = run(&mut tr, &[touch(19, RawKind::Up, 1160, 100, 10)]);
        assert!(out.is_empty());
    }

    #[test]
    fn cancel_all_cancels_live_and_lifted_contacts() {
        let mut tr = ContactTracker::new(GRACE);
        let out = run(
            &mut tr,
            &[
                touch(1, RawKind::Down, 100, 100, 0),
                touch(2, RawKind::Down, 900, 100, 0),
                touch(2, RawKind::Up, 900, 100, 50),
            ],
        );
        assert_eq!(downs(&out), 2);
        let mut out = Vec::new();
        tr.cancel_all(&mut out);
        assert_eq!(out.len(), 2);
        assert!(out.iter().all(|e| matches!(e, ContactEvent::Cancel { .. })));
        assert!(tick(&mut tr, 1000).is_empty(), "no End after a cancel");
        // The finger still down never acts after the cancel.
        let out = run(
            &mut tr,
            &[
                touch(1, RawKind::Move, 300, 100, 1010),
                touch(1, RawKind::Up, 300, 100, 1020),
            ],
        );
        assert!(out.is_empty());
    }

    #[test]
    fn a_raw_cancel_cancels_its_contact() {
        let mut tr = ContactTracker::new(GRACE);
        let out = run(
            &mut tr,
            &[
                raw(Source::Mouse, 0, RawKind::Down, 100, 100, 0),
                raw(Source::Mouse, 0, RawKind::Cancel, 0, 0, 10),
            ],
        );
        assert!(matches!(out[1], ContactEvent::Cancel { .. }));
        assert_eq!(tr.len(), 0);
    }

    #[test]
    fn moves_coalesce_within_a_batch() {
        let mut tr = ContactTracker::new(GRACE);
        let out = run(
            &mut tr,
            &[
                touch(1, RawKind::Down, 100, 100, 0),
                touch(1, RawKind::Move, 110, 100, 5),
                touch(1, RawKind::Move, 120, 100, 10),
                touch(1, RawKind::Move, 130, 100, 15),
            ],
        );
        assert_eq!(out.len(), 2);
        match out[1] {
            ContactEvent::Move { at, t_ms, .. } => {
                assert_eq!(at, CanvasPt::new(130.0, 100.0));
                assert_eq!(t_ms, 15);
            }
            ref e => panic!("expected Move, got {e:?}"),
        }
    }

    #[test]
    fn lift_velocity_covers_the_last_100_ms() {
        let mut tr = ContactTracker::new(GRACE);
        let mut evs = vec![touch(1, RawKind::Down, 0, 360, 0)];
        // Slow for 200 ms, then 1000 px/s for the last 100 ms.
        for i in 1..=20 {
            evs.push(touch(1, RawKind::Move, i, 360, i as u64 * 10));
        }
        for i in 1..=10 {
            evs.push(touch(
                1,
                RawKind::Move,
                20 + i * 10,
                360,
                200 + i as u64 * 10,
            ));
        }
        evs.push(touch(1, RawKind::Up, 120, 360, 300));
        let out = run(&mut tr, &evs);
        let v = out
            .iter()
            .find_map(|e| match e {
                ContactEvent::Lift { velocity, .. } => Some(*velocity),
                _ => None,
            })
            .unwrap();
        assert!((v.0 - 1000.0).abs() < 1.0, "vx = {}", v.0);
        assert!(v.1.abs() < 0.01);
    }

    #[test]
    fn a_still_release_has_no_velocity() {
        let mut tr = ContactTracker::new(GRACE);
        let out = run(
            &mut tr,
            &[
                touch(1, RawKind::Down, 100, 100, 0),
                touch(1, RawKind::Up, 100, 100, 400),
            ],
        );
        assert!(matches!(
            out[1],
            ContactEvent::Lift {
                velocity: (0.0, 0.0),
                ..
            }
        ));
    }

    #[test]
    fn wheel_and_secondary_pass_through_inside_the_canvas() {
        let mut tr = ContactTracker::new(GRACE);
        let out = run(
            &mut tr,
            &[
                raw(
                    Source::Mouse,
                    0,
                    RawKind::Wheel {
                        delta: -120,
                        horizontal: false,
                    },
                    640,
                    360,
                    0,
                ),
                raw(Source::Mouse, 0, RawKind::Secondary, 10, 10, 5),
            ],
        );
        assert_eq!(
            out,
            vec![
                ContactEvent::Wheel {
                    at: CanvasPt::new(640.0, 360.0),
                    delta: -120,
                    horizontal: false,
                    source: Source::Mouse
                },
                ContactEvent::Secondary {
                    at: CanvasPt::new(10.0, 10.0),
                    source: Source::Mouse
                },
            ]
        );
        let mut out = Vec::new();
        let ev = raw(
            Source::Mouse,
            0,
            RawKind::Wheel {
                delta: 120,
                horizontal: false,
            },
            640,
            60,
            0,
        );
        tr.feed(&ev, &letterbox_map(), &mut out);
        assert!(out.is_empty(), "wheel over a bar is dropped");
    }
}
