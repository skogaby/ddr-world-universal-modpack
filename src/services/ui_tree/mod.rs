//! UI Tree — reading the game's own UI rectangles (touch design §4.2, R18,
//! R43).
//!
//! The `sequence::` screens (song select, mode select, results, …) are
//! trees of `sequence::Component`s on the 1280×720 canvas: a local position
//! relative to the parent, a size, an own enable flag and a
//! "visible last frame" flag. This service walks those trees for the touch
//! layer: [`hit`] (the deepest accepted node under a point, with its parent
//! and child index), [`visible_nodes`] (what the rect-outline diagnostic
//! draws), [`rect`], [`children`], [`grid_cur_index`], plus the roots:
//! [`song_select_view`] (the existing loader-chain walk: transition
//! sequence → active child → derived `selectmusic_view_child_offset` →
//! View, identity-checked) and [`current_sequence`] / [`discover`] (a
//! bounded pointer scan of the live sequence for objects of a resolved
//! class, directly or one hop through a holder). [`clip_rect`] reads named
//! Flash clip bounds through libafp's exports (R18 source 2).
//!
//! Song-select helpers added by the touch steps: the MusicPanel's grid and
//! busy flag ([`music_panel_grid`], [`music_panel_input_ready`]), grid
//! selection through the game's own `find_nearest_valid`
//! ([`select_grid_child`]), neighbour geometry ([`grid_items_around`]), the
//! difficulty / folder panel states, and the grid follow fields of the
//! pixel-follow drag ([`grid_scroll`], [`grid_set_rate`],
//! [`grid_add_offset`]). Those three are the only calls here that change
//! game state: [`select_grid_child`] calls the game's routine after
//! re-validating both handles, the other two write the follow fields after
//! re-validating the grid and probing `memory::is_writable`.
//!
//! **Ownership.** Read-only service with no hook of its own: callers (the
//! touch-controls router and diagnostics) run it from the frame pump or a
//! topmost emitter. **Degradation.** Missing Component layout or vtables →
//! [`available`] stays false and every query returns `None` (one WARN);
//! optional derivations (song-select view link, music panel, follow fields,
//! panel flags, libafp clip exports) each report their own readiness and
//! only their callers' feature goes inert.
//!
//! **Safety.** Every offset comes from `SignatureStore` (`derive_ui_tree`);
//! [`init`] is all-or-nothing ([`available`]). Every pointer read out of a
//! game object is probed (`memory::readable_region` / `is_readable`) and
//! every node's vtable identity-checked before use (`component.rs`); walks
//! are bounded (≤ [`walk::MAX_NODES`] nodes per [`walk::Budget`], depth ≤ 32) and
//! every public entry point is panic-contained. Game thread only (the frame
//! pump and the topmost emitters run there): the trees are only consistent
//! between the game's updates.
//!
//! Modules: `walk` (pure algorithms), `classes` (pure class table),
//! `clip_math` (pure clip transform), `component` (game-memory reader),
//! `afp_bounds` (libafp clip bounds), `results` (the stage-result screen:
//! state, window actors, tab bars, the game's tab step), `entry` (mode
//! select's input state / panel tree, the language window and the game's
//! language step), `afp_inspector` + pure `afp_inspector_logic` (the
//! operator-only libafp inspector, R59: libafp's internal point hit-test,
//! original libafp 2.13.7t1 only, inert elsewhere), `option_tab` (the
//! options overlay's tab cursor moved with the game's own `move_cursor`,
//! R93).

pub mod afp_bounds;
pub mod afp_inspector;
pub mod afp_inspector_logic;
pub mod classes;
pub mod clip_math;
pub mod component;
pub mod eam_entry;
pub mod entry;
pub mod key_gate;
pub mod option_tab;
pub mod payment;
pub mod results;
pub mod walk;

use std::sync::atomic::{AtomicBool, Ordering};

use once_cell::sync::OnceCell;

use crate::core::module_resolver::GameModule;
use crate::core::signatures::{SignatureStore, UI_CLASS_VTABLES};
use crate::services::scene_manager;
use crate::{log_info, log_warn};

pub use classes::UiClass;
pub use component::{NodeRef, ObjRef};
pub use eam_entry::{
    agreement_focus, eam_available, eam_family, eam_windows, name_instant_available,
    name_write_cursor, region_focus, region_instant_available, EamReject, EamWindow, YesNo,
};
pub use entry::{
    language_actor, language_jump, language_window, mode_screen, mode_select_available, ModeScreen,
};
pub use key_gate::KeyReject;
pub use option_tab::{option_tab_jump, option_tab_jump_available};
pub use payment::{payment_jump, payment_jump_available, payment_windows, PaymentWindow};
pub use results::{result_available, result_move_tab, result_screen, result_tabs, ResultScreen};
pub use walk::{Budget, Rect};

use component::{ClassTable, Context, GameTree, GridFollow, Layout};

static CTX: OnceCell<Context> = OnceCell::new();
/// `selectmusic_view_vftable` + `selectmusic_view_child_offset` (the song
/// preview's loader-chain derivations), or `None`.
static VIEW_LINK: OnceCell<(usize, usize)> = OnceCell::new();
static PANIC_WARNED: AtomicBool = AtomicBool::new(false);

/// Offset of the running scene sequence on the `TransitionSequence` — the
/// accessor `quick_restart_or_fail`, `quick_logout`, `song_reset` and the
/// song preview already use (`ACTIVE_CHILD_OFFSET`).
const TS_ACTIVE_CHILD_OFFSET: usize = 0x58;
/// Actor tree-flags dword and its dying/destroyed mask (`quick_logout`'s
/// documented pair, shared with the song preview's walk).
const TREE_FLAGS_OFFSET: usize = 0x20;
const TREE_FLAGS_DEAD_MASK: u32 = 0x24;
/// Bytes of a sequence / actor [`discover`] scans (design §4.2).
const DISCOVER_SCAN: usize = 0x600;
/// Results [`discover`] returns per class.
const DISCOVER_MAX: usize = 4;

/// A hit-test result.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub node: NodeRef,
    pub class: UiClass,
    pub rect: Rect,
    pub parent: Option<NodeRef>,
    pub parent_class: Option<UiClass>,
    /// Slot in the parent's children.
    pub index: usize,
}

/// A node reached by [`visible_nodes`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VisibleNode {
    pub node: NodeRef,
    pub class: UiClass,
    pub rect: Rect,
    pub depth: usize,
}

/// Per-build actor state resolved from the code that reads it (R43).
/// v1 needs none; later steps add variants with their derivations.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DerivedField {}

/// Resolve everything from the signature store (all-or-nothing). Returns
/// [`available`].
pub fn init(signatures: &SignatureStore, module: &GameModule) -> bool {
    if CTX.get().is_some() {
        return true;
    }
    let (Some(l), Some(update_fn)) = (
        signatures.component_layout(),
        signatures.get_address("component_update_visibility"),
    ) else {
        log_warn!("UiTree: Component layout unresolved -- UI tree unavailable");
        return false;
    };
    let mut entries = Vec::new();
    for (class, store) in classes::CLASSES {
        if !UI_CLASS_VTABLES.iter().any(|(n, _)| n == store) {
            log_warn!("UiTree: class {} has no signature-table entry", store);
            continue;
        }
        if let Some(vt) = signatures.get_address(store) {
            entries.push((vt as usize, *class));
        }
    }
    let Some(component_vt) = signatures.get_address("ui_vt_component") else {
        log_warn!("UiTree: Component vtable unresolved -- UI tree unavailable");
        return false;
    };
    let ctx = Context {
        layout: Layout {
            parent: l.parent,
            children: l.children,
            pos: l.pos,
            size: l.size,
            enable: l.enable,
            visible: l.visible,
            name: signatures.component_name_offset(),
            cur_index: signatures.grid_cur_index_offset(),
        },
        classes: ClassTable::new(entries),
        module: (module.base as usize, module.base as usize + module.size),
        update_fn: update_fn as usize,
        find_nearest_valid: signatures
            .get_address("grid_find_nearest_valid")
            .map(|p| p as usize),
        music_ready: signatures.music_panel_input_ready_offset(),
        music_grid: signatures.music_panel_grid_offset(),
        difficulty_active: signatures.difficulty_panel_active_offset(),
        folder_ready: signatures.folder_panel_input_ready_offset(),
        frame_confirm: signatures.folder_frame_confirm_offset(),
        grid_follow: signatures.grid_follow_layout().map(|g| GridFollow {
            follow: g.follow,
            target: g.target,
            rate: g.rate,
            axis: g.axis,
            offset: g.offset,
        }),
        dispatcher_gates: signatures.dispatcher_gate_offsets(),
        filter_ready: signatures.filter_panel_input_ready_offset(),
        filter_focus: signatures.filter_panel_focus_offset(),
        sort_layer: signatures.sort_card_layer_offset(),
        result: signatures.result_screen_layout(),
        mode: signatures.mode_select_layout(),
        language: signatures.language_window_layout(),
        payment: signatures.payment_window_layout(),
        eam: signatures.eam_entry_layout(),
        option_tab: signatures.option_tab_cursor_layout(),
    };
    // The shared update must be Component's own slot 5.
    // SAFETY: the vtable was RTTI-resolved inside gamemdx with 8 in-module slots.
    let slot5 = unsafe { ((component_vt as usize + 5 * 8) as *const usize).read_unaligned() };
    if slot5 != ctx.update_fn {
        log_warn!(
            "UiTree: Component vtable slot 5 is not update_visibility -- UI tree unavailable"
        );
        return false;
    }
    let classes_n = ctx.classes.len();
    if let (Some(vt), Some(off)) = (
        signatures.get_address("selectmusic_view_vftable"),
        signatures.selectmusic_view_child_offset(),
    ) {
        if Some(vt as usize) != ctx.classes.vtable_of(UiClass::View) {
            log_warn!("UiTree: selectmusic_view_vftable differs from the View RTTI primary vtable");
        }
        let _ = VIEW_LINK.set((vt as usize, off));
    }
    let _ = CTX.set(ctx);
    log_info!(
        "UiTree: ready ({} classes, cur_index={}, names={}, song-select view link={}, clip bounds={}, grid select={}, music panel ready/grid={}/{}, difficulty active={}, folder ready/frame={}/{}, grid follow={}, dispatcher gates={}, filter ready/focus={}/{}, sort bar={}, result screen={}, mode select={}, language jump={}, payment={}/{}, e-amusement entry={}, tab jump={})",
        classes_n,
        signatures.grid_cur_index_offset().is_some(),
        signatures.component_name_offset().is_some(),
        VIEW_LINK.get().is_some(),
        afp_bounds::available(),
        CTX.get().is_some_and(|c| c.find_nearest_valid.is_some()),
        signatures.music_panel_input_ready_offset().is_some(),
        signatures.music_panel_grid_offset().is_some(),
        signatures.difficulty_panel_active_offset().is_some(),
        signatures.folder_panel_input_ready_offset().is_some(),
        signatures.folder_frame_confirm_offset().is_some(),
        signatures.grid_follow_layout().is_some(),
        signatures.dispatcher_gate_offsets().is_some(),
        signatures.filter_panel_input_ready_offset().is_some(),
        signatures.filter_panel_focus_offset().is_some(),
        signatures.sort_card_layer_offset().is_some(),
        signatures.result_screen_layout().is_some(),
        signatures.mode_select_layout().is_some(),
        signatures.language_window_layout().is_some(),
        signatures.payment_window_layout().is_some(),
        signatures
            .payment_window_layout()
            .is_some_and(|l| l.move_fn.is_some()),
        signatures.eam_entry_layout().is_some(),
        signatures.option_tab_cursor_layout().is_some()
    );
    true
}

pub fn available() -> bool {
    CTX.get().is_some()
}

/// Run `f` over a fresh one-frame reader, panic-contained.
fn with_tree<R>(f: impl FnOnce(&mut GameTree) -> Option<R>) -> Option<R> {
    let ctx = CTX.get()?;
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut t = GameTree::new(ctx);
        f(&mut t)
    })) {
        Ok(r) => r,
        Err(_) => {
            if !PANIC_WARNED.swap(true, Ordering::Relaxed) {
                log_warn!("UiTree: panic contained in a tree read");
            }
            None
        }
    }
}

/// The class of a (re-validated) node.
pub fn class_of(n: NodeRef) -> UiClass {
    with_tree(|t| t.revalidate(n).then(|| t.class(n))).unwrap_or(UiClass::Unknown)
}

/// The node's canvas rectangle.
pub fn rect(n: NodeRef) -> Option<Rect> {
    with_tree(|t| {
        if !t.revalidate(n) {
            return None;
        }
        walk::rect(t, n)
    })
}

/// Effectively enabled and on screen as of the game's last update.
pub fn visible(n: NodeRef) -> bool {
    with_tree(|t| Some(t.revalidate(n) && walk::Tree::visible(t, n))).unwrap_or(false)
}

/// The node's valid children (bounded).
pub fn children(n: NodeRef) -> Vec<NodeRef> {
    with_tree(|t| {
        if !t.revalidate(n) {
            return None;
        }
        let count = walk::Tree::child_count(t, n);
        Some(
            (0..count)
                .filter_map(|i| walk::Tree::child(t, n, i))
                .collect(),
        )
    })
    .unwrap_or_default()
}

/// The deepest visible node under canvas point `(x, y)` in `root`'s tree
/// whose class `accept` takes (children before parents, later siblings
/// first).
pub fn hit(
    root: NodeRef,
    x: f64,
    y: f64,
    budget: &mut Budget,
    accept: impl Fn(UiClass) -> bool,
) -> Option<Hit> {
    with_tree(|t| {
        if !t.revalidate(root) {
            return None;
        }
        // The class lookup needs the reader; it is pure (vtable → table).
        let ctx = t.ctx;
        let accept_node = |n: NodeRef| accept(class_in(ctx, n));
        let v = walk::hit(t, root, (x, y), budget, &accept_node)?;
        Some(Hit {
            node: v.node,
            class: class_in(ctx, v.node),
            rect: v.rect,
            parent: v.parent,
            parent_class: v.parent.map(|p| class_in(ctx, p)),
            index: v.index,
        })
    })
}

/// The class for a vtable already validated by the reader.
fn class_in(ctx: &Context, n: NodeRef) -> UiClass {
    ctx.classes.class(n.vtable()).unwrap_or(UiClass::Unknown)
}

/// Every visible, on-canvas node of `root`'s tree whose class `accept`
/// takes, at most `cap`.
pub fn visible_nodes(
    root: NodeRef,
    budget: &mut Budget,
    cap: usize,
    accept: impl Fn(UiClass) -> bool,
) -> Vec<VisibleNode> {
    with_tree(|t| {
        if !t.revalidate(root) {
            return None;
        }
        let ctx = t.ctx;
        let accept_node = |n: NodeRef| accept(class_in(ctx, n));
        let mut out = Vec::new();
        walk::collect_visible(t, root, budget, cap, &accept_node, &mut out);
        Some(
            out.into_iter()
                .map(|v| VisibleNode {
                    node: v.node,
                    class: class_in(ctx, v.node),
                    rect: v.rect,
                    depth: v.depth,
                })
                .collect(),
        )
    })
    .unwrap_or_default()
}

/// Per class: nodes reached and how many were visible, plus whether the
/// walk was truncated (diagnostics).
pub fn census(root: NodeRef, budget: &mut Budget) -> (Vec<(UiClass, usize, usize)>, bool) {
    with_tree(|t| {
        if !t.revalidate(root) {
            return None;
        }
        let ctx = t.ctx;
        let mut out: Vec<(UiClass, usize, usize)> = Vec::new();
        let truncated = walk::walk(t, root, budget, |v| {
            let c = class_in(ctx, v.node);
            match out.iter_mut().find(|e| e.0 == c) {
                Some(e) => {
                    e.1 += 1;
                    e.2 += v.visible as usize;
                }
                None => out.push((c, 1, v.visible as usize)),
            }
        });
        Some((out, truncated))
    })
    .unwrap_or_default()
}

/// `GridPanel::cur_index` of `grid`.
pub fn grid_cur_index(grid: NodeRef) -> Option<usize> {
    with_tree(|t| {
        if !t.revalidate(grid) {
            return None;
        }
        t.grid_cur_index(grid)
    })
}

/// One grid child read by [`grid_items_around`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GridItem {
    pub index: usize,
    pub node: NodeRef,
    pub class: UiClass,
    pub rect: Rect,
    /// Effectively enabled and on screen as of the last update.
    pub visible: bool,
    /// The node's own enable flag (`options_scroll` masks rows with it while
    /// their visible flag keeps its last value).
    pub enabled: bool,
}

/// Widest window [`grid_items_around`] reads (either side).
const GRID_WINDOW_MAX: usize = 32;

/// The children of `grid` at slots `center ± radius` (taken modulo the
/// child count, so a ring's far end is included; each slot once), with
/// class, rectangle and visibility. Slots that fail validation are left
/// out. `None` when the grid does not validate. Game thread.
pub fn grid_items_around(grid: NodeRef, center: usize, radius: usize) -> Option<Vec<GridItem>> {
    with_tree(|t| {
        if !t.revalidate(grid) || t.class(grid) != UiClass::GridPanel {
            return None;
        }
        let count = walk::Tree::child_count(t, grid);
        if count == 0 {
            return Some(Vec::new());
        }
        let radius = radius.min(GRID_WINDOW_MAX);
        let center = center % count;
        let mut slots: Vec<usize> = Vec::with_capacity(2 * radius + 1);
        for off in 0..=2 * radius {
            let i = (center + count - radius % count + off) % count;
            if !slots.contains(&i) {
                slots.push(i);
            }
        }
        let ctx = t.ctx;
        let mut out = Vec::with_capacity(slots.len());
        for index in slots {
            let Some(node) = walk::Tree::child(t, grid, index) else {
                continue;
            };
            let Some(rect) = walk::rect(t, node) else {
                continue;
            };
            out.push(GridItem {
                index,
                node,
                class: class_in(ctx, node),
                rect,
                visible: walk::Tree::visible(t, node),
                enabled: walk::Tree::enabled(t, node),
            });
        }
        Some(out)
    })
}

/// A GridPanel's scroll-follow state (pixel-follow drag, design R54): the
/// values on the grid's scroll axis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GridScroll {
    /// The scroll axis is y (the song wheel); x for the folder carousel.
    pub axis_y: bool,
    /// Easing rate per frame (0 while a drag holds it).
    pub rate: f64,
    /// The offset follows the current item.
    pub follow: bool,
    /// Where the current item rests (grid-local).
    pub target: f64,
    /// The scroll offset.
    pub offset: f64,
    /// `cur_index` and that child's grid-local position (offset included,
    /// as of the game's last update).
    pub cur_index: usize,
    pub cur_pos: f64,
}

impl GridScroll {
    /// The current item's displacement from its rest place (+ = down /
    /// right).
    pub fn displacement(&self) -> f64 {
        self.cur_pos - self.target
    }
}

/// Whether the scroll-follow fields derived on this build.
pub fn grid_follow_available() -> bool {
    CTX.get().is_some_and(|c| c.grid_follow.is_some())
}

fn grid_follow_of(t: &mut GameTree, grid: NodeRef) -> Option<GridFollow> {
    let g = t.ctx.grid_follow?;
    (t.revalidate(grid) && t.class(grid) == UiClass::GridPanel).then_some(g)
}

/// A GridPanel's scroll-follow state (game thread).
pub fn grid_scroll(grid: NodeRef) -> Option<GridScroll> {
    with_tree(|t| {
        let g = grid_follow_of(t, grid)?;
        let p = grid.ptr();
        let axis_y = t.read_usize(p + g.axis)? != 0;
        let along = if axis_y { 8 } else { 0 };
        let cur_index = t.grid_cur_index(grid)?;
        let child = walk::Tree::child(t, grid, cur_index)?;
        let (cx, cy) = walk::Tree::local(t, child)?;
        Some(GridScroll {
            axis_y,
            rate: t.read_f64(p + g.rate)?,
            follow: t.read_u8(p + g.follow)? != 0,
            target: t.read_f64(p + g.target + along)?,
            offset: t.read_f64(p + g.offset + along)?,
            cur_index,
            cur_pos: if axis_y { cy } else { cx },
        })
    })
}

/// Set a GridPanel's follow rate (`false` when the grid does not
/// validate or the store is refused).
pub fn grid_set_rate(grid: NodeRef, rate: f64) -> bool {
    with_tree(|t| {
        let g = grid_follow_of(t, grid)?;
        Some(t.write_f64(grid.ptr() + g.rate, rate))
    })
    .unwrap_or(false)
}

/// Add `delta` to a GridPanel's scroll offset on its axis.
pub fn grid_add_offset(grid: NodeRef, delta: f64) -> bool {
    with_tree(|t| {
        let g = grid_follow_of(t, grid)?;
        let p = grid.ptr();
        let along = if t.read_usize(p + g.axis)? != 0 { 8 } else { 0 };
        let at = p + g.offset + along;
        let v = t.read_f64(at)? + delta;
        Some(t.write_f64(at, v))
    })
    .unwrap_or(false)
}

/// The node's parent Component (`None` at a root or when it does not
/// validate).
pub fn parent(n: NodeRef) -> Option<NodeRef> {
    with_tree(|t| {
        if !t.revalidate(n) {
            return None;
        }
        walk::Tree::parent(t, n).ok().flatten()
    })
}

/// A MusicPanel's wheel `GridPanel` (derived field, identity-checked).
pub fn music_panel_grid(panel: NodeRef) -> Option<NodeRef> {
    let off = CTX.get()?.music_grid?;
    with_tree(|t| {
        if !t.revalidate(panel) || t.class(panel) != UiClass::MusicPanel {
            return None;
        }
        let p = t.read_usize(panel.ptr() + off)?;
        let g = t.component(p)?;
        (t.class(g) == UiClass::GridPanel).then_some(g)
    })
}

/// A MusicPanel's `input_ready` flag: false during the 1 s busy window
/// after every relayout, when the panel swallows input. `None` when the
/// offset did not derive or the handle does not validate.
pub fn music_panel_input_ready(panel: NodeRef) -> Option<bool> {
    let off = CTX.get()?.music_ready?;
    with_tree(|t| {
        if !t.revalidate(panel) || t.class(panel) != UiClass::MusicPanel {
            return None;
        }
        t.read_u8(panel.ptr() + off).map(|v| v != 0)
    })
}

/// A derived byte flag of a `class` panel (`None` when the offset did not
/// derive or the handle does not validate).
fn panel_flag(n: NodeRef, class: UiClass, off: impl Fn(&Context) -> Option<usize>) -> Option<bool> {
    let off = off(CTX.get()?)?;
    with_tree(|t| {
        if !t.revalidate(n) || t.class(n) != class {
            return None;
        }
        t.read_u8(n.ptr() + off).map(|v| v != 0)
    })
}

/// DifficultyPanel `is_active`: false for 0.3 s after the window opens
/// and after everyone decided, when the panel swallows input.
pub fn difficulty_panel_active(panel: NodeRef) -> Option<bool> {
    panel_flag(panel, UiClass::DifficultyPanel, |c| c.difficulty_active)
}

/// FolderPanel input-ready: false while the folder window swallows input.
pub fn folder_panel_ready(panel: NodeRef) -> Option<bool> {
    panel_flag(panel, UiClass::FolderPanel, |c| c.folder_ready)
}

/// FolderFrame: its confirmation dialog is armed (the confirm callback is
/// set — LEFT/RIGHT choose, START confirms).
pub fn folder_frame_armed(frame: NodeRef) -> Option<bool> {
    let off = CTX.get()?.frame_confirm?;
    with_tree(|t| {
        if !t.revalidate(frame) || t.class(frame) != UiClass::FolderFrame {
            return None;
        }
        t.read_usize(frame.ptr() + off).map(|v| v != 0)
    })
}

/// Why [`select_grid_child`] did not select.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectReject {
    /// `find_nearest_valid` or the tree is unavailable.
    Unavailable,
    /// The grid or child handle no longer validates.
    Stale,
    /// The grid is not effectively enabled and on screen.
    Hidden,
    /// The child slot holds another object now.
    SlotChanged,
    /// The grid's MusicPanel is inside its relayout busy window, or its
    /// FolderPanel does not take input yet.
    Busy,
}

/// The selection result: `cur_index` before and after.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Selected {
    pub before: Option<usize>,
    pub after: Option<usize>,
}

impl Selected {
    pub fn changed(&self) -> bool {
        self.before != self.after
    }
}

/// Select child `index` of `grid` with the game's own
/// `find_nearest_valid` (design §5.4): only when both handles still
/// validate, the grid is effectively enabled and was on screen last frame,
/// `children[index]` is still `child`, and — for the song wheel / the
/// folder carousel — its MusicPanel / FolderPanel takes input. Game thread.
pub fn select_grid_child(
    grid: NodeRef,
    index: usize,
    child: NodeRef,
) -> Result<Selected, SelectReject> {
    let Some(ctx) = CTX.get() else {
        return Err(SelectReject::Unavailable);
    };
    let Some(select) = ctx.find_nearest_valid else {
        return Err(SelectReject::Unavailable);
    };
    let Ok(i) = i32::try_from(index) else {
        return Err(SelectReject::SlotChanged);
    };
    with_tree(|t| {
        Some((|| {
            if !t.revalidate(grid) || t.class(grid) != UiClass::GridPanel || !t.revalidate(child) {
                return Err(SelectReject::Stale);
            }
            if !walk::Tree::visible(t, grid) {
                return Err(SelectReject::Hidden);
            }
            if walk::Tree::child(t, grid, index) != Some(child) {
                return Err(SelectReject::SlotChanged);
            }
            if let Ok(Some(panel)) = walk::Tree::parent(t, grid) {
                let busy_at = match t.class(panel) {
                    UiClass::MusicPanel => ctx.music_ready,
                    UiClass::FolderPanel => ctx.folder_ready,
                    _ => None,
                };
                if let Some(off) = busy_at {
                    if t.read_u8(panel.ptr() + off).is_some_and(|v| v == 0) {
                        return Err(SelectReject::Busy);
                    }
                }
            }
            let before = t.grid_cur_index(grid);
            // SAFETY: `find_nearest_valid(GridPanel*, int)` resolved by
            // derive_grid_selection; the grid validated just above (class,
            // readable, enabled, child slot intact); game thread.
            unsafe {
                let f: unsafe extern "system" fn(usize, i32) = std::mem::transmute(select);
                f(grid.ptr(), i);
            }
            let after = GameTree::new(ctx).grid_cur_index(grid);
            Ok(Selected { before, after })
        })())
    })
    .unwrap_or(Err(SelectReject::Unavailable))
}

/// The Component's name string (diagnostics).
pub fn name_of(n: NodeRef) -> Option<String> {
    with_tree(|t| {
        if !t.revalidate(n) {
            return None;
        }
        t.name(n)
    })
}

/// The live scene sequence (`TransitionSequence` active child): readable,
/// not dying, vtable inside gamemdx.
pub fn current_sequence() -> Option<ObjRef> {
    let ts = scene_manager::current_transition_sequence()? as usize;
    with_tree(|t| {
        let child = t.read_usize(ts + TS_ACTIVE_CHILD_OFFSET)?;
        if child == 0 || child % 8 != 0 || !t.probe.ok(child, TREE_FLAGS_OFFSET + 4) {
            return None;
        }
        let flags = t.read_i32(child + TREE_FLAGS_OFFSET)? as u32;
        if flags & TREE_FLAGS_DEAD_MASK != 0 {
            return None;
        }
        let vt = t.read_usize(child)?;
        let (m0, m1) = t.ctx.module;
        (vt % 8 == 0 && vt >= m0 && vt + 8 <= m1).then(|| component::node_ref(child, vt))
    })
}

/// Whether `obj` (from [`current_sequence`] / [`discover`]) is of `class`.
pub fn is_class(obj: ObjRef, class: UiClass) -> bool {
    CTX.get()
        .is_some_and(|ctx| ctx.classes.vtable_of(class) == Some(obj.vtable()))
}

/// The song-select View: the live sequence is a `SelectMusicSequence`
/// (canonical scenes 25, 47, 49) and its derived View field holds an
/// object with the View vtable.
pub fn song_select_view() -> Option<NodeRef> {
    let (view_vt, child_off) = *VIEW_LINK.get()?;
    let seq = current_sequence()?;
    if !is_class(seq, UiClass::SelectMusicSequence) {
        return None;
    }
    with_tree(|t| {
        let view = t.read_usize(seq.ptr() + child_off)?;
        let n = t.component(view)?;
        (n.vtable() == view_vt).then_some(n)
    })
}

/// Objects of `class` referenced from the first 0x600 bytes of `root`:
/// pointer fields whose target has `class`'s vtable, directly or one hop
/// through a holder (a pointer to a field holding the object pointer).
/// At most four, in field order.
pub fn discover(root: ObjRef, class: UiClass) -> Vec<ObjRef> {
    let Some(want) = CTX.get().and_then(|c| c.classes.vtable_of(class)) else {
        return Vec::new();
    };
    scan_fields(root, DISCOVER_MAX, |vt, _| vt == want)
}

/// Every Component (any class, including unlisted ones) referenced from
/// `root`'s first 0x600 bytes, directly or one hop through a holder, at
/// most `max` — the diagnostics' generic roots.
pub fn discover_components(root: ObjRef, max: usize) -> Vec<NodeRef> {
    scan_fields(root, max, |_, c| c.is_component())
}

fn scan_fields(root: ObjRef, max: usize, want: impl Fn(usize, UiClass) -> bool) -> Vec<ObjRef> {
    with_tree(|t| {
        let mut out: Vec<ObjRef> = Vec::new();
        let push = |t: &mut GameTree, p: usize, out: &mut Vec<ObjRef>| -> bool {
            if p == root.ptr() || out.iter().any(|o| o.ptr() == p) {
                return false;
            }
            let Some((n, class)) = t.object(p, 8) else {
                return false;
            };
            if !want(n.vtable(), class) {
                return false;
            }
            if class.is_component() && t.component(p).is_none() {
                return false;
            }
            out.push(n);
            true
        };
        let mut off = 8;
        while off < DISCOVER_SCAN && out.len() < max {
            let Some(p) = t.read_usize(root.ptr() + off) else {
                break;
            };
            off += 8;
            if p == 0 || p % 8 != 0 {
                continue;
            }
            if push(t, p, &mut out) {
                continue;
            }
            // One hop: a holder whose first qword is the object.
            if let Some(q) = t.read_usize(p) {
                if q != 0 && q % 8 == 0 {
                    push(t, q, &mut out);
                }
            }
        }
        Some(out)
    })
    .unwrap_or_default()
}

/// Per-build actor state (R43): `None` until a field is added and resolved.
pub fn derived_field<T>(_obj: ObjRef, field: DerivedField) -> Option<T> {
    match field {}
}

/// Named Flash clip bounds (see [`afp_bounds::clip_rect`]).
pub fn clip_rect(layer: u32, path: &str) -> Option<Rect> {
    afp_bounds::clip_rect(layer, path)
}

/// Named Flash clip drawn bounds (see [`afp_bounds::clip_draw_rect`]).
pub fn clip_draw_rect(layer: u32, path: &str) -> Option<Rect> {
    afp_bounds::clip_draw_rect(layer, path)
}

/// Whether a named clip and every clip above it are visible (see
/// [`afp_bounds::clip_visible`]).
pub fn clip_visible(layer: u32, path: &str) -> Option<bool> {
    afp_bounds::clip_visible(layer, path)
}

/// Widest grid [`grid_children`] reads.
const GRID_ALL_MAX: usize = 128;

/// Every child of `grid` (at most 128 slots; `None` when the grid does not
/// validate or holds more) with class, rectangle and visibility. Game
/// thread.
pub fn grid_children(grid: NodeRef) -> Option<Vec<GridItem>> {
    with_tree(|t| {
        if !t.revalidate(grid) || t.class(grid) != UiClass::GridPanel {
            return None;
        }
        let count = walk::Tree::child_count(t, grid);
        if count > GRID_ALL_MAX {
            return None;
        }
        let ctx = t.ctx;
        let mut out = Vec::with_capacity(count);
        for index in 0..count {
            let Some(node) = walk::Tree::child(t, grid, index) else {
                continue;
            };
            let Some(rect) = walk::rect(t, node) else {
                continue;
            };
            out.push(GridItem {
                index,
                node,
                class: class_in(ctx, node),
                rect,
                visible: walk::Tree::visible(t, node),
                enabled: walk::Tree::enabled(t, node),
            });
        }
        Some(out)
    })
}

/// Parent hops a containment check follows.
const MAX_HOPS: usize = 32;

/// `ancestor` is `n` or on its parent chain.
fn within_in(t: &mut GameTree, n: NodeRef, ancestor: NodeRef) -> bool {
    let mut cur = n;
    for _ in 0..MAX_HOPS {
        if cur == ancestor {
            return true;
        }
        match walk::Tree::parent(t, cur) {
            Ok(Some(p)) => cur = p,
            _ => return false,
        }
    }
    false
}

/// The top of `n`'s parent chain.
fn root_in(t: &mut GameTree, n: NodeRef) -> Option<NodeRef> {
    let mut cur = n;
    for _ in 0..MAX_HOPS {
        match walk::Tree::parent(t, cur) {
            Ok(Some(p)) => cur = p,
            Ok(None) => return Some(cur),
            Err(_) => return None,
        }
    }
    None
}

/// The gate of a component-level key (R46): `target` and `within` (the
/// window it is meant for) validate, are effectively enabled and were on
/// screen last frame, `target` is inside `within`, and the
/// `InputEventDispatcher` among the children of the tree's root (song
/// select: the View's) is enabled with `side` enabled — the gates a real
/// press passes. Game thread.
pub fn component_key_gate(target: NodeRef, within: NodeRef, side: usize) -> Result<(), KeyReject> {
    let Some((en_off, pl_off)) = CTX.get().and_then(|c| c.dispatcher_gates) else {
        return Err(KeyReject::Unavailable);
    };
    with_tree(|t| {
        let valid = t.revalidate(target) && t.revalidate(within);
        let mut facts = key_gate::KeyFacts {
            valid,
            target_visible: false,
            within_visible: false,
            inside: false,
            dispatcher: None,
            side,
        };
        if valid {
            facts.target_visible = walk::Tree::visible(t, target);
            facts.within_visible = walk::Tree::visible(t, within);
            facts.inside = within_in(t, target, within);
            if let Some(root) = root_in(t, within) {
                let count = walk::Tree::child_count(t, root).min(64);
                let mut dispatcher = None;
                for i in 0..count {
                    if let Some(c) = walk::Tree::child(t, root, i) {
                        if t.class(c) == UiClass::InputEventDispatcher {
                            dispatcher = Some(c);
                            break;
                        }
                    }
                }
                if let Some(d) = dispatcher {
                    let p = d.ptr();
                    let read = |t: &mut GameTree, off: usize| t.read_u8(p + off).map(|v| v != 0);
                    if let (Some(e), Some(p0), Some(p1)) =
                        (read(t, en_off), read(t, pl_off), read(t, pl_off + 1))
                    {
                        facts.dispatcher = Some((e, [p0, p1]));
                    }
                }
            }
        }
        Some(key_gate::key_gate(facts))
    })
    .unwrap_or(Err(KeyReject::Unavailable))
}

/// FilterPanel input-ready (false while it swallows input, after opening).
pub fn filter_panel_ready(panel: NodeRef) -> Option<bool> {
    panel_flag(panel, UiClass::FilterPanel, |c| c.filter_ready)
}

/// FilterPanel focus: `true` = the category grid has focus.
pub fn filter_panel_category_focus(panel: NodeRef) -> Option<bool> {
    panel_flag(panel, UiClass::FilterPanel, |c| c.filter_focus)
}

/// The BM2D layer id of a SortCard's bottom bar ("music_card_bottom"),
/// when it is built (`None` otherwise or when the field did not derive).
/// The field's pointer must be a slot of the BM2D layer pool.
pub fn sort_bar_layer(card: NodeRef) -> Option<u32> {
    let off = CTX.get()?.sort_layer?;
    let entry = with_tree(|t| {
        if !t.revalidate(card) || t.class(card) != UiClass::SortCard {
            return None;
        }
        t.read_usize(card.ptr() + off)
    })?;
    crate::services::bm2d_api::pool_entry_layer_id(entry)
}

/// Named Flash clip box regardless of visibility (see
/// [`afp_bounds::clip_box`]).
pub fn clip_box(layer: u32, path: &str) -> Option<Rect> {
    afp_bounds::clip_box(layer, path)
}
