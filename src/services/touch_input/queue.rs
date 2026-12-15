//! The bounded raw-event queue between capture (window thread) and the
//! per-frame drain (game thread) (`services::touch_input`).
//!
//! Capacity [`CAPACITY`]. A full queue makes room by dropping its oldest
//! Move — a later Move or the lift carries the position on, so a lost
//! Move costs nothing but resolution. Down / Up / Cancel are never dropped
//! while room can be made: with no Move to drop, a new Move, Wheel or
//! Secondary is dropped instead, and a lifecycle event displaces the
//! oldest Wheel / Secondary or, failing that, grows the queue by up to
//! [`LIFECYCLE_SLACK`]. Only past that (the drain is not running at all)
//! is a lifecycle event dropped.
//!
//! Pure and `crate::`-free; mounted by `scripts/validate_touch_controls.sh`.

use std::collections::VecDeque;

use super::contacts::{RawEvent, RawKind};

/// Events held before the overflow policy applies.
pub const CAPACITY: usize = 256;
/// Extra room for Down / Up / Cancel in a queue full of them.
pub const LIFECYCLE_SLACK: usize = 64;

/// What [`RawQueue::push`] did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pushed {
    Queued,
    /// Queued after dropping the oldest Move / Wheel / Secondary.
    QueuedDroppedOld,
    /// The new event (a Move, Wheel or Secondary) was dropped.
    DroppedNew,
    /// A Down / Up / Cancel was dropped: the queue is full past its slack.
    DroppedLifecycle,
}

impl Pushed {
    /// Something was lost.
    pub fn overflowed(self) -> bool {
        self != Pushed::Queued
    }
}

fn is_lifecycle(kind: RawKind) -> bool {
    matches!(kind, RawKind::Down | RawKind::Up | RawKind::Cancel)
}

pub struct RawQueue {
    buf: VecDeque<RawEvent>,
    cap: usize,
}

impl RawQueue {
    /// An empty queue; allocates nothing until [`RawQueue::reserve`].
    pub const fn new() -> Self {
        Self {
            buf: VecDeque::new(),
            cap: CAPACITY,
        }
    }

    /// Allocate the full capacity up front, so pushes on the window thread
    /// never reallocate.
    pub fn reserve(&mut self) {
        let want = self.cap + LIFECYCLE_SLACK;
        if self.buf.capacity() < want {
            self.buf.reserve(want - self.buf.len());
        }
    }

    pub fn len(&self) -> usize {
        self.buf.len()
    }

    pub fn is_empty(&self) -> bool {
        self.buf.is_empty()
    }

    pub fn clear(&mut self) {
        self.buf.clear();
    }

    pub fn push(&mut self, ev: RawEvent) -> Pushed {
        if self.buf.len() < self.cap {
            self.buf.push_back(ev);
            return Pushed::Queued;
        }
        if let Some(i) = self.buf.iter().position(|e| e.kind == RawKind::Move) {
            self.buf.remove(i);
            self.buf.push_back(ev);
            return Pushed::QueuedDroppedOld;
        }
        if !is_lifecycle(ev.kind) {
            return Pushed::DroppedNew;
        }
        if let Some(i) = self.buf.iter().position(|e| !is_lifecycle(e.kind)) {
            self.buf.remove(i);
            self.buf.push_back(ev);
            return Pushed::QueuedDroppedOld;
        }
        if self.buf.len() < self.cap + LIFECYCLE_SLACK {
            self.buf.push_back(ev);
            return Pushed::Queued;
        }
        Pushed::DroppedLifecycle
    }

    /// Move up to `max` of the oldest events onto `out`, oldest first.
    pub fn drain_into(&mut self, out: &mut Vec<RawEvent>, max: usize) {
        let n = self.buf.len().min(max);
        out.extend(self.buf.drain(..n));
    }
}

impl Default for RawQueue {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::super::contacts::Source;
    use super::*;

    fn ev(kind: RawKind, t: u64) -> RawEvent {
        RawEvent {
            source: Source::Touch,
            id: 1,
            kind,
            client: (0, 0),
            qpc_ms: t,
            activation: false,
        }
    }

    fn times(q: &mut RawQueue) -> Vec<u64> {
        let mut out = Vec::new();
        q.drain_into(&mut out, usize::MAX);
        out.iter().map(|e| e.qpc_ms).collect()
    }

    #[test]
    fn queues_in_order_below_capacity() {
        let mut q = RawQueue::new();
        q.reserve();
        assert_eq!(q.push(ev(RawKind::Down, 1)), Pushed::Queued);
        assert_eq!(q.push(ev(RawKind::Move, 2)), Pushed::Queued);
        assert_eq!(q.push(ev(RawKind::Up, 3)), Pushed::Queued);
        assert_eq!(times(&mut q), vec![1, 2, 3]);
        assert!(q.is_empty());
    }

    #[test]
    fn a_full_queue_drops_its_oldest_move_for_a_down() {
        let mut q = RawQueue::new();
        q.push(ev(RawKind::Down, 0));
        for t in 1..CAPACITY as u64 {
            q.push(ev(RawKind::Move, t));
        }
        assert_eq!(q.len(), CAPACITY);
        assert_eq!(q.push(ev(RawKind::Up, 999)), Pushed::QueuedDroppedOld);
        assert_eq!(q.len(), CAPACITY);
        let t = times(&mut q);
        assert_eq!(t.first(), Some(&0), "the Down survives");
        assert_eq!(t.get(1), Some(&2), "Move t=1 was the oldest Move");
        assert_eq!(t.last(), Some(&999));
    }

    #[test]
    fn a_new_move_replaces_the_oldest_move() {
        let mut q = RawQueue::new();
        for t in 0..CAPACITY as u64 {
            q.push(ev(RawKind::Move, t));
        }
        assert!(q.push(ev(RawKind::Move, 999)).overflowed());
        let t = times(&mut q);
        assert_eq!(t.len(), CAPACITY);
        assert_eq!(t.first(), Some(&1));
        assert_eq!(t.last(), Some(&999));
    }

    #[test]
    fn without_moves_lifecycle_is_kept_and_extras_are_dropped() {
        let mut q = RawQueue::new();
        for t in 0..CAPACITY as u64 {
            let kind = if t % 2 == 0 {
                RawKind::Down
            } else {
                RawKind::Up
            };
            q.push(ev(kind, t));
        }
        assert_eq!(q.push(ev(RawKind::Move, 900)), Pushed::DroppedNew);
        assert_eq!(
            q.push(ev(
                RawKind::Wheel {
                    delta: 120,
                    horizontal: false,
                },
                901
            )),
            Pushed::DroppedNew
        );
        assert_eq!(q.push(ev(RawKind::Secondary, 902)), Pushed::DroppedNew);
        assert_eq!(q.push(ev(RawKind::Cancel, 903)), Pushed::Queued);
        assert_eq!(q.len(), CAPACITY + 1);
        let t = times(&mut q);
        assert_eq!(t.last(), Some(&903));
        assert!(!t.contains(&900));
    }

    #[test]
    fn a_lifecycle_event_displaces_the_oldest_wheel_before_growing() {
        let mut q = RawQueue::new();
        q.push(ev(
            RawKind::Wheel {
                delta: 120,
                horizontal: false,
            },
            0,
        ));
        for t in 1..CAPACITY as u64 {
            q.push(ev(RawKind::Down, t));
        }
        assert_eq!(q.push(ev(RawKind::Up, 999)), Pushed::QueuedDroppedOld);
        assert_eq!(q.len(), CAPACITY);
        assert_eq!(times(&mut q).first(), Some(&1));
    }

    #[test]
    fn lifecycle_is_dropped_only_past_the_slack() {
        let mut q = RawQueue::new();
        for t in 0..(CAPACITY + LIFECYCLE_SLACK) as u64 {
            assert!(!q.push(ev(RawKind::Down, t)).overflowed());
        }
        assert_eq!(q.push(ev(RawKind::Up, 9999)), Pushed::DroppedLifecycle);
        assert_eq!(q.len(), CAPACITY + LIFECYCLE_SLACK);
    }

    #[test]
    fn drain_respects_the_frame_budget() {
        let mut q = RawQueue::new();
        for t in 0..100 {
            q.push(ev(RawKind::Move, t));
        }
        let mut out = Vec::new();
        q.drain_into(&mut out, 64);
        assert_eq!(out.len(), 64);
        assert_eq!(out.first().map(|e| e.qpc_ms), Some(0));
        assert_eq!(out.last().map(|e| e.qpc_ms), Some(63));
        assert_eq!(q.len(), 36);
        assert_eq!(times(&mut q).first(), Some(&64));
    }
}
