//! The filter overlay (design R51, §4.7 `filter.rs`).
//!
//! The FilterPanel holds two `GridPanel`s, told apart by their children:
//! the **category grid** (FilterCategoryButtons, then the "return" and
//! "deselect all" VirtualButtons, in that order — `FilterPanel` resource
//! setup 0x137370) and the **item grid** (the current category's
//! FilterButtons and its group Reset VirtualButton, rebuilt whenever a
//! category is selected). VirtualButtons have no geometry: they are hit
//! through their clips in `filter_root` (`song_select_clips::Kind::Filter`).
//!
//! A tap is planned by [`overlay_logic::plan_filter`] from the panel's
//! focus byte (derived) and actuated as `GridSelect`s plus START **sent to
//! the panel itself** through `send_key_event` (`ComponentKey`, each only
//! while the focus byte reads what the plan expects), with the way back
//! to the categories by the panel's own LEFT at the item row's start — see
//! `overlay_logic`'s module doc for why (no live spike; the decision rests
//! on `FilterPanel::handleInput`). Each step runs only when the previous
//! one landed, all in the frame of the tap. A tap off the panel, a right
//! click (`right_click_back`) or a two-finger tap = pinpad 7 (back).
//!
//! Inert (one WARN) when `send_key_event`, the dispatcher gates or the
//! panel's focus / ready bytes did not derive.

use std::sync::atomic::{AtomicBool, Ordering};

use crate::services::touch_input::gesture::SecondaryBy;
use crate::services::touch_input::{self, ShapeSet, TouchEvent};
use crate::services::ui_tree::{self, GridItem, NodeRef, UiClass};
use crate::{log_info, log_warn};

use super::super::actuation::{
    ActuationCmd, ActuationQueue, AfterCond, CmdId, GridTarget, KeyRequire,
};
use super::super::attribution;
use super::super::semantic;
use super::overlay_logic::{self as logic, Area, FilterGrid, FilterHit, FilterStep, FilterView};
use super::song_select_clips::{self as clips, Kind};
use super::FrameContext;

/// Pinpad key of "back".
const BACK_PINPAD_KEY: usize = 7;
/// The START key code.
const KEY_START: i32 = 0;
/// Minimum time between two filter actions of one side (the game locks a
/// player's input 0.2 s after each press).
pub const ACTION_INTERVAL_MS: u64 = 200;
const MAX_CONTACTS: usize = 4;

/// Taps and the two-finger back.
pub const SHAPES: ShapeSet = ShapeSet {
    drag: false,
    long_press: false,
    swipe: false,
    double_tap: false,
    two_finger_tap: true,
};

static INERT_WARNED: AtomicBool = AtomicBool::new(false);

/// One grid as read now.
struct LiveGrid {
    grid: NodeRef,
    items: Vec<GridItem>,
}

impl LiveGrid {
    fn node(&self, index: usize) -> Option<NodeRef> {
        self.items.iter().find(|i| i.index == index).map(|i| i.node)
    }

    fn of_class(&self, class: UiClass) -> impl Iterator<Item = &GridItem> {
        self.items.iter().filter(move |i| i.class == class)
    }

    fn visible_rects(&self, class: UiClass) -> Vec<(usize, Area)> {
        self.of_class(class)
            .filter(|i| i.visible && i.rect.is_finite())
            .map(|i| (i.index, (i.rect.x0, i.rect.y0, i.rect.x1, i.rect.y1)))
            .collect()
    }
}

/// The panel as read now.
struct LiveFilter {
    categories: LiveGrid,
    items: LiveGrid,
    view: FilterView,
    return_index: Option<usize>,
    deselect_index: Option<usize>,
    reset_index: Option<usize>,
}

fn read(panel: NodeRef, now_ms: u64) -> Option<LiveFilter> {
    let mut grids: Vec<LiveGrid> = ui_tree::children(panel)
        .into_iter()
        .filter(|c| ui_tree::class_of(*c) == UiClass::GridPanel)
        .filter_map(|grid| {
            Some(LiveGrid {
                grid,
                items: ui_tree::grid_children(grid)?,
            })
        })
        .collect();
    let cat_at = grids.iter().position(|g| {
        g.items
            .iter()
            .any(|i| i.class == UiClass::FilterCategoryButton)
    })?;
    let categories = grids.swap_remove(cat_at);
    let items = grids.into_iter().next()?;
    let cat_vbs: Vec<usize> = categories
        .of_class(UiClass::VirtualButton)
        .map(|i| i.index)
        .collect();
    let reset_index = items
        .of_class(UiClass::VirtualButton)
        .map(|i| i.index)
        .last();
    let [ret, des, reset] = clips::with_cache(|c| {
        c.targets(
            Kind::Filter,
            [
                clips::FILTER_RETURN,
                clips::FILTER_DESELECT_ALL,
                clips::FILTER_GROUP_RESET,
            ],
            now_ms,
        )
    })
    .unwrap_or([None; 3]);
    let grid_rect = |g: &LiveGrid| {
        ui_tree::rect(g.grid)
            .filter(|r| r.is_finite())
            .map(|r| (r.x0, r.y0, r.x1, r.y1))
    };
    let view = FilterView {
        categories: categories.visible_rects(UiClass::FilterCategoryButton),
        items: items.visible_rects(UiClass::FilterButton),
        return_clip: ret.filter(|_| cat_vbs.first().is_some()),
        deselect_clip: des.filter(|_| cat_vbs.get(1).is_some()),
        reset_clip: reset.filter(|_| reset_index.is_some()),
        grids: [grid_rect(&categories), grid_rect(&items)]
            .into_iter()
            .flatten()
            .collect(),
    };
    Some(LiveFilter {
        return_index: cat_vbs.first().copied(),
        deselect_index: cat_vbs.get(1).copied(),
        reset_index,
        categories,
        items,
        view,
    })
}

/// The rectangle of what `hit` presses (the highlight).
fn hit_rect(v: &FilterView, hit: FilterHit) -> Option<Area> {
    let find = |list: &[(usize, Area)], i: usize| list.iter().find(|(j, _)| *j == i).map(|t| t.1);
    match hit {
        FilterHit::Category(i) => find(&v.categories, i),
        FilterHit::Item(i) => find(&v.items, i),
        FilterHit::Return => v.return_clip,
        FilterHit::DeselectAll => v.deselect_clip,
        FilterHit::GroupReset => v.reset_clip,
        FilterHit::Nothing | FilterHit::Outside => None,
    }
}

fn available() -> bool {
    semantic::component_keys_available()
}

#[derive(Default)]
pub struct FilterOverlay {
    contacts: Vec<(u32, Option<Area>)>,
    last_ms: [Option<u64>; 2],
}

impl FilterOverlay {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn reset(&mut self) {
        self.contacts.clear();
        self.last_ms = [None; 2];
    }

    pub fn highlight(&self) -> Option<(f32, f32, f32, f32)> {
        self.contacts
            .iter()
            .rev()
            .find_map(|(_, r)| *r)
            .map(|r| (r.0 as f32, r.1 as f32, r.2 as f32, r.3 as f32))
    }

    fn end(&mut self, contact: u32) -> bool {
        let seen = self.contacts.iter().any(|(c, _)| *c == contact);
        self.contacts.retain(|(c, _)| *c != contact);
        seen
    }

    pub fn on_event(
        &mut self,
        panel: NodeRef,
        ev: &TouchEvent,
        ctx: &FrameContext,
        out: &mut ActuationQueue,
    ) {
        match *ev {
            TouchEvent::Down { contact, at, .. } => {
                self.end(contact);
                if self.contacts.len() >= MAX_CONTACTS {
                    self.contacts.remove(0);
                }
                let rect = read(panel, ctx.now_ms).and_then(|l| {
                    hit_rect(
                        &l.view,
                        logic::filter_hit(&l.view, (f64::from(at.x), f64::from(at.y))),
                    )
                });
                self.contacts.push((contact, rect));
            }
            TouchEvent::Tap { contact, at } => {
                if self.end(contact) {
                    self.tap(panel, (f64::from(at.x), f64::from(at.y)), ctx, out);
                }
            }
            TouchEvent::DragStart { contact, .. } | TouchEvent::LongPress { contact, .. } => {
                if let Some(c) = self.contacts.iter_mut().find(|(c, _)| *c == contact) {
                    c.1 = None;
                }
            }
            TouchEvent::DragEnd { contact, .. }
            | TouchEvent::Swipe { contact, .. }
            | TouchEvent::Cancel { contact } => {
                self.end(contact);
            }
            TouchEvent::Secondary { at, by } => {
                if by == SecondaryBy::RightClick && !super::super::right_click_back() {
                    return;
                }
                back(at.x, ctx, out);
            }
            _ => {}
        }
    }

    fn tap(
        &mut self,
        panel: NodeRef,
        at: (f64, f64),
        ctx: &FrameContext,
        out: &mut ActuationQueue,
    ) {
        let Some(live) = read(panel, ctx.now_ms) else {
            return trace(format_args!("tap ignored (grids not found)"));
        };
        let hit = logic::filter_hit(&live.view, at);
        let target = match hit {
            FilterHit::Outside => return back(at.0 as f32, ctx, out),
            FilterHit::Nothing => return trace(format_args!("tap on the panel, no target")),
            FilterHit::Category(i) => Some((FilterGrid::Categories, i)),
            FilterHit::Return => live.return_index.map(|i| (FilterGrid::Categories, i)),
            FilterHit::DeselectAll => live.deselect_index.map(|i| (FilterGrid::Categories, i)),
            FilterHit::Item(i) => Some((FilterGrid::Items, i)),
            FilterHit::GroupReset => live.reset_index.map(|i| (FilterGrid::Items, i)),
        };
        let Some((grid, index)) = target else {
            return;
        };
        if !available() {
            if !INERT_WARNED.swap(true, Ordering::Relaxed) {
                log_warn!("TouchControls: filter overlay taps unavailable on this build (send_key_event unresolved)");
            }
            return;
        }
        let focus = match (
            ui_tree::filter_panel_ready(panel),
            ui_tree::filter_panel_category_focus(panel),
        ) {
            (Some(true), Some(true)) => FilterGrid::Categories,
            (Some(true), Some(false)) => FilterGrid::Items,
            (Some(false), _) => return trace(format_args!("tap ignored (panel not taking input)")),
            _ => {
                if !INERT_WARNED.swap(true, Ordering::Relaxed) {
                    log_warn!("TouchControls: filter overlay taps unavailable on this build (focus byte unresolved)");
                }
                return;
            }
        };
        let Some(side) = attribution::attribute(ctx.sides, None, at.0 as f32) else {
            return;
        };
        let Some(last) = self.last_ms.get_mut(side) else {
            return;
        };
        if last.is_some_and(|t| ctx.now_ms.saturating_sub(t) < ACTION_INTERVAL_MS) {
            return trace(format_args!("tap ignored (too soon)"));
        }
        let cat_cur = ui_tree::grid_cur_index(live.categories.grid);
        let category_is_button = cat_cur.is_some_and(|c| {
            live.categories
                .items
                .iter()
                .any(|i| i.index == c && i.class == UiClass::FilterCategoryButton)
        });
        let row_start = ui_tree::grid_cur_index(live.items.grid)
            .and_then(|cur| logic::row_start(&live.view.items, cur));
        let Some(steps) = logic::plan_filter(grid, index, focus, category_is_button, row_start)
        else {
            return trace(format_args!(
                "tap ignored (the category cursor is on return / deselect all)"
            ));
        };
        *last = Some(ctx.now_ms);
        let mut prev: Option<(CmdId, AfterCond)> = None;
        for (n, step) in steps.iter().enumerate() {
            let (cmd, next_cond) = match *step {
                FilterStep::ToCategories => (
                    ActuationCmd::FilterToCategories { panel, side },
                    AfterCond::Succeeded,
                ),
                FilterStep::Select { grid, index } => {
                    let g = match grid {
                        FilterGrid::Categories => &live.categories,
                        FilterGrid::Items => &live.items,
                    };
                    let Some(child) = g.node(index) else {
                        return;
                    };
                    // The row-start select only prepares the way back:
                    // the panel's LEFT loop corrects a miss.
                    let to_categories = steps.get(n + 1) == Some(&FilterStep::ToCategories);
                    (
                        ActuationCmd::GridSelect {
                            target: GridTarget {
                                grid: g.grid,
                                index,
                                child,
                            },
                        },
                        if to_categories {
                            AfterCond::Succeeded
                        } else {
                            AfterCond::Landed
                        },
                    )
                }
                FilterStep::Start { focus } => (
                    ActuationCmd::ComponentKey {
                        target: panel,
                        within: panel,
                        key: KEY_START,
                        side,
                        require: KeyRequire::FilterFocus(focus == FilterGrid::Categories),
                    },
                    AfterCond::Succeeded,
                ),
            };
            let cmd = match prev {
                Some((id, when)) => ActuationCmd::After {
                    id,
                    when,
                    then: Box::new(cmd),
                },
                None => cmd,
            };
            let Some(id) = out.push_tracked(cmd) else {
                return;
            };
            prev = Some((id, next_cond));
        }
        trace(format_args!(
            "P{} {:?} -> {} step(s) (focus {:?})",
            side + 1,
            hit,
            steps.len(),
            focus
        ));
    }
}

fn back(x: f32, ctx: &FrameContext, out: &mut ActuationQueue) {
    let Some(side) = attribution::attribute(ctx.sides, None, x) else {
        return;
    };
    out.push(ActuationCmd::PinpadPulse {
        side,
        key: BACK_PINPAD_KEY,
    });
    trace(format_args!("back (P{} pinpad 7)", side + 1));
}

fn trace(args: std::fmt::Arguments) {
    if touch_input::log_input() && !touch_input::redacted() {
        log_info!("TouchControls: filter {}", args);
    }
}
