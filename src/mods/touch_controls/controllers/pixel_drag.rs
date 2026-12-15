//! Pixel-follow drag on a `GridPanel` (design R54, D33; the folder
//! carousel by D32) — the game-facing half of [`pixel_drag_math`].
//!
//! While a drag (or the flick's coast after it) runs on a grid, the
//! grid's follow rate is held at 0 and the finger's travel on the grid's
//! axis is added to its scroll offset from the frame pump (the game's next
//! `GridPanel::onUpdate` lays its children out from scratch and adds the
//! offset, so a write is consumed in order); the cards move with the
//! finger from the slop exit on. Each frame the current item's
//! displacement from its rest place is re-read; past half a pitch the
//! selection follows the content one item (`GridSelect` + the grid's move /
//! switch sound — previews and the info panel change per item as with
//! buttons). On release the rate read at the start is restored and the
//! game's own easing settles the current item; a flick first coasts
//! ([`Momentum`]).
//!
//! **Restore on every exit path.** The held grid and its rate live in one
//! process-wide record, released by [`release_all`] — called on release /
//! cancel / coast end ([`PixelDrag`]), when the grid's window stops owning
//! input, on a new contact's end after it stopped a coast, on the scene
//! callback, the router's reset / deactivate (mod disable) and its panic
//! containment, and by [`PixelDrag`]'s `Drop`. A restore writes only when
//! the handle still validates and the rate still reads 0 (ours).
//!
//! Needs `ui_tree::grid_follow_available()` (`derive_grid_follow`);
//! without it song select keeps the stepped motion (Step 6 / D32).
//!
//! [`pixel_drag_math`]: super::pixel_drag_math
//! [`Momentum`]: super::pixel_drag_math::Momentum

use std::sync::Mutex;

use crate::log_info;
use crate::services::touch_input;
use crate::services::ui_tree::{self, NodeRef, UiClass};

use super::super::actuation::{
    ActuationCmd, ActuationQueue, AfterCond, CmdId, CmdState, GridTarget, Outcome,
};
use super::pixel_drag_math::{Axis, Follow, Neighbours};
use super::wheel_math::RowItem;

/// Grid slots read on each side of the current item per frame.
const WINDOW: usize = 8;
/// A dropped selection (busy window) is retried after this long.
const RETRY_MS: u64 = 150;
/// A coast stopped by a touch is released after this long at the latest
/// (the contact's end normally releases it first).
const FROZEN_MAX_MS: u64 = 3000;

/// The grid whose rate is held and the rate it had.
#[derive(Clone, Copy, Debug)]
struct Held {
    grid: NodeRef,
    rate: f64,
}

static HELD: Mutex<Option<Held>> = Mutex::new(None);

fn trace(args: std::fmt::Arguments) {
    if touch_input::log_input() && !touch_input::redacted() {
        log_info!("TouchControls: pixel drag {}", args);
    }
}

/// Restore the held grid's follow rate (if any). Safe to call from any
/// exit path; game thread.
pub fn release_all(why: &str) {
    let held = match HELD.lock() {
        Ok(mut g) => g.take(),
        Err(p) => p.into_inner().take(),
    };
    let Some(h) = held else {
        return;
    };
    let ours = ui_tree::grid_scroll(h.grid).is_some_and(|s| s.rate == 0.0);
    let restored = ours && ui_tree::grid_set_rate(h.grid, h.rate);
    trace(format_args!(
        "rate {} ({})",
        if restored {
            "restored"
        } else {
            "not restored (grid gone or changed)"
        },
        why
    ));
}

fn held_grid() -> Option<NodeRef> {
    HELD.lock().ok().and_then(|g| g.map(|h| h.grid))
}

/// Hold `grid`'s rate at 0 (keeps an existing hold of the same grid).
fn hold(grid: NodeRef) -> bool {
    if held_grid() == Some(grid) {
        return true;
    }
    release_all("another grid");
    let Some(s) = ui_tree::grid_scroll(grid) else {
        return false;
    };
    // Only a following grid with a sane easing rate (0.75 as built).
    if !s.follow || !(s.rate > 0.0 && s.rate <= 1.0) {
        trace(format_args!(
            "refused (follow {}, rate {:.3})",
            s.follow, s.rate
        ));
        return false;
    }
    if let Ok(mut g) = HELD.lock() {
        *g = Some(Held { grid, rate: s.rate });
    } else {
        return false;
    }
    if !ui_tree::grid_set_rate(grid, 0.0) {
        if let Ok(mut g) = HELD.lock() {
            *g = None;
        }
        return false;
    }
    trace(format_args!("rate {:.3} held", s.rate));
    true
}

/// What a grid's items are, and the sound a step plays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GridKind {
    /// The song wheel (wheel items, MusicPanel's move sound).
    Wheel,
    /// The folder carousel (FolderCards, FolderPanel's switch sound).
    Carousel,
}

impl GridKind {
    fn selectable(self, c: UiClass) -> bool {
        match self {
            GridKind::Wheel => c.is_wheel_item(),
            GridKind::Carousel => c == UiClass::FolderCard,
        }
    }

    fn sound(self) -> ActuationCmd {
        match self {
            GridKind::Wheel => ActuationCmd::MoveSound,
            GridKind::Carousel => ActuationCmd::FolderSwitchSound,
        }
    }
}

/// How a [`PixelDrag::tick`] went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tick {
    Idle,
    Running,
    /// The follow ended this frame (rate restored).
    Ended,
}

/// One grid's pixel-follow (see the module doc).
pub struct PixelDrag {
    grid: Option<NodeRef>,
    kind: GridKind,
    axis: Axis,
    follow: Follow,
    /// The last selection step and the index it aims at.
    last_select: Option<(CmdId, usize)>,
    /// The current index the follow expects.
    known_cur: Option<usize>,
    retry_at_ms: u64,
    /// A touch stopped the coast: the rate stays held (the content stays
    /// where it is) until that contact ends or drags again.
    frozen: Option<(u32, u64)>,
}

impl Default for PixelDrag {
    fn default() -> Self {
        Self::new()
    }
}

impl PixelDrag {
    pub const fn new() -> Self {
        Self {
            grid: None,
            kind: GridKind::Wheel,
            axis: Axis::Y,
            follow: Follow::new(),
            last_select: None,
            known_cur: None,
            retry_at_ms: 0,
            frozen: None,
        }
    }

    /// Whether pixel-follow can run on this build.
    pub fn available() -> bool {
        ui_tree::grid_follow_available()
    }

    /// The rate is held (dragging, coasting or frozen).
    pub fn holding(&self) -> bool {
        self.grid.is_some()
    }

    pub fn coasting(&self) -> bool {
        self.follow.coasting()
    }

    pub fn kind(&self) -> Option<GridKind> {
        self.grid.map(|_| self.kind)
    }

    /// Start following a drag on `grid` (`false`: not possible — the
    /// caller falls back to stepped motion).
    pub fn begin(&mut self, grid: NodeRef, kind: GridKind) -> bool {
        if self.grid.is_some_and(|g| g != grid) {
            self.end("another grid");
        }
        let Some(s) = ui_tree::grid_scroll(grid) else {
            return false;
        };
        let axis = if s.axis_y { Axis::Y } else { Axis::X };
        if !hold(grid) {
            return false;
        }
        self.grid = Some(grid);
        self.kind = kind;
        self.axis = axis;
        self.follow.begin();
        self.last_select = None;
        self.known_cur = Some(s.cur_index);
        self.frozen = None;
        trace(format_args!(
            "begin ({:?}, axis {:?}, displacement {:.0})",
            kind,
            axis,
            s.displacement()
        ));
        true
    }

    /// The finger moved `delta` canvas px.
    pub fn drag(&mut self, delta: (f64, f64)) {
        self.follow.drag(self.axis.of(delta));
    }

    /// The finger lifted with `velocity` (px/s).
    pub fn release(&mut self, velocity: (f64, f64), fling_min: f64, now_ms: u64) {
        let Some(grid) = self.grid else {
            return;
        };
        let v = self.axis.of(velocity);
        let state = ui_tree::grid_scroll(grid);
        let d = state.map_or(0.0, |s| s.displacement());
        let n = state
            .map(|s| self.neighbours(grid, s.cur_index))
            .unwrap_or_default();
        self.follow.release(v, fling_min, d, &n, now_ms);
        trace(format_args!(
            "release {:.0} px/s{}",
            v,
            if self.follow.coasting() {
                " -> coast"
            } else {
                ""
            }
        ));
    }

    /// A new contact landed (`contact`): a running coast stops where it is
    /// (the rate stays held until [`Self::contact_ended`]); a drag is
    /// ended.
    pub fn touch_down(&mut self, contact: u32, now_ms: u64) -> bool {
        if self.grid.is_none() {
            return false;
        }
        if self.follow.coasting() {
            self.follow.cancel();
            self.frozen = Some((contact, now_ms));
            trace(format_args!("coast stopped by a touch"));
            return true;
        }
        self.end("new contact");
        false
    }

    /// The contact that stopped a coast ended without dragging: settle.
    pub fn contact_ended(&mut self, contact: u32) -> bool {
        if self.frozen.is_some_and(|(c, _)| c == contact) {
            self.end("touch lifted");
            return true;
        }
        false
    }

    /// Whether `contact` stopped the coast (its tap is swallowed).
    pub fn stopped_by(&self, contact: u32) -> bool {
        self.frozen.is_some_and(|(c, _)| c == contact)
    }

    /// End now and restore the rate (no coast).
    pub fn end(&mut self, why: &str) {
        let was = self.grid.take().is_some();
        self.follow.cancel();
        self.last_select = None;
        self.known_cur = None;
        self.frozen = None;
        if was {
            release_all(why);
        }
    }

    fn neighbours(&self, grid: NodeRef, cur: usize) -> Neighbours {
        self.neighbours_and_items(grid, cur).0
    }

    /// The neighbours and the slots read (index, child).
    fn neighbours_and_items(
        &self,
        grid: NodeRef,
        cur: usize,
    ) -> (Neighbours, Vec<(usize, NodeRef)>) {
        let Some(items) = ui_tree::grid_items_around(grid, cur, WINDOW) else {
            return (Neighbours::default(), Vec::new());
        };
        let rows: Vec<RowItem> = items
            .iter()
            .map(|i| RowItem {
                index: i.index,
                rect: (i.rect.x0, i.rect.y0, i.rect.x1, i.rect.y1),
                selectable: self.kind.selectable(i.class) && i.visible && i.rect.height() >= 1.0,
            })
            .collect();
        (
            super::pixel_drag_math::neighbours(&rows, cur, self.axis),
            items.iter().map(|i| (i.index, i.node)).collect(),
        )
    }

    /// One frame (game thread, from the controller's tick).
    pub fn tick(&mut self, now_ms: u64, out: &mut ActuationQueue) -> Tick {
        let Some(grid) = self.grid else {
            return Tick::Idle;
        };
        if let Some((_, since)) = self.frozen {
            if now_ms.saturating_sub(since) >= FROZEN_MAX_MS {
                self.end("stopped coast timed out");
                return Tick::Ended;
            }
            return Tick::Running;
        }
        if !self.follow.active() {
            self.end("idle");
            return Tick::Ended;
        }
        if held_grid() != Some(grid) {
            self.end("hold lost");
            return Tick::Ended;
        }
        let Some(s) = ui_tree::grid_scroll(grid) else {
            self.end("grid gone");
            return Tick::Ended;
        };
        if s.rate != 0.0 {
            self.end("rate changed by the game");
            return Tick::Ended;
        }
        // Selection bookkeeping: one step in flight; the index must be the
        // one we know or the one we asked for.
        let mut can_select = now_ms >= self.retry_at_ms;
        if let Some((id, aim)) = self.last_select {
            match out.state(id) {
                CmdState::Queued => can_select = false,
                CmdState::Ran(Outcome::Dropped) => {
                    self.last_select = None;
                    self.retry_at_ms = now_ms + RETRY_MS;
                    can_select = false;
                }
                _ => {
                    // Ours ran (find_nearest_valid may land next to `aim`).
                    let _ = aim;
                    self.last_select = None;
                    self.known_cur = Some(s.cur_index);
                }
            }
        }
        if self.known_cur != Some(s.cur_index) && self.last_select.is_none() {
            self.end("selection moved by the game");
            return Tick::Ended;
        }
        let (n, items) = self.neighbours_and_items(grid, s.cur_index);
        let step = self.follow.tick(now_ms, s.displacement(), &n, can_select);
        if step.delta != 0.0 && !ui_tree::grid_add_offset(grid, step.delta) {
            self.end("offset write refused");
            return Tick::Ended;
        }
        if let Some(dir) = step.select {
            self.select(grid, &n, &items, dir, out);
        }
        if step.done {
            self.end(if step.select.is_some() {
                "settled (last step queued)"
            } else {
                "settled"
            });
            return Tick::Ended;
        }
        Tick::Running
    }

    fn select(
        &mut self,
        grid: NodeRef,
        n: &Neighbours,
        items: &[(usize, NodeRef)],
        dir: i32,
        out: &mut ActuationQueue,
    ) {
        let Some(step) = n.get(dir) else {
            return;
        };
        let Some(&(_, child)) = items.iter().find(|(i, _)| *i == step.index) else {
            return;
        };
        let id = out.push_tracked(ActuationCmd::GridSelect {
            target: GridTarget {
                grid,
                index: step.index,
                child,
            },
        });
        if let Some(id) = id {
            out.push(ActuationCmd::After {
                id,
                when: AfterCond::Changed,
                then: Box::new(self.kind.sound()),
            });
            self.last_select = Some((id, step.index));
        }
        trace(format_args!(
            "step {} -> [{}] (pitch {:.0})",
            if dir > 0 { "later" } else { "earlier" },
            step.index,
            step.pitch
        ));
    }
}

impl Drop for PixelDrag {
    fn drop(&mut self) {
        if self.grid.is_some() {
            self.end("dropped");
        }
    }
}
