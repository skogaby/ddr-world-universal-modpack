//! Pure Component-tree algorithms (design §4.2): parent-chain world
//! position, rectangles, the bounded walk, the hit test and the outline
//! collector — over the [`Tree`] trait, so the game-memory reader
//! (`component.rs`) and the host tests share one implementation.
//!
//! Bounds: one [`Budget`] (≤ [`MAX_NODES`] nodes, shared by every walk of a
//! frame) and depth ≤ [`MAX_DEPTH`] (also caps the parent chain, so a
//! cyclic parent pointer ends the climb). A walk that hits either bound
//! stops descending and reports `truncated`.
//!
//! Visibility: a disabled node's whole subtree is skipped (the game ANDs
//! the enable flag down the chain). A node that is enabled but not visible
//! is not reported itself, but its children are still walked (grid
//! children can lie outside their parent's rectangle, and each child's own
//! `last_visible` already includes the enable chain) — except when its
//! rectangle lies outside the game's view area (the canvas widened 20% per
//! side, `Component::in_view`): such a child slot is skipped without a node
//! visit. That keeps huge item lists cheap (the ALL MUSIC wheel holds every
//! song as a grid child, thousands of them, a dozen on screen); slot
//! inspections have their own, larger bound ([`MAX_SLOTS`]).
//!
//! Hit order: children before parents, later siblings first (later
//! children are drawn on top); the deepest accepted node wins.
//!
//! Pure and `crate::`-free (`scripts/validate_touch_controls.sh`).

/// Nodes visited per frame, across every walk sharing a [`Budget`].
pub const MAX_NODES: usize = 4096;
/// Tree depth (and parent-chain length) bound.
pub const MAX_DEPTH: usize = 32;
/// Child slots inspected per frame (cheap off-screen skips included).
pub const MAX_SLOTS: usize = 65536;

/// The game's view area: the 1280×720 canvas widened 20% per side.
fn in_view_area(r: &Rect) -> bool {
    r.x1 > -256.0 && r.x0 < 1536.0 && r.y1 > -144.0 && r.y0 < 864.0
}

/// An axis-aligned canvas rectangle `[x0, x1) × [y0, y1)` (1280×720 px).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
}

impl Rect {
    /// From a position and a size (negative sizes are normalised).
    pub fn from_pos_size(x: f64, y: f64, w: f64, h: f64) -> Self {
        Self {
            x0: x.min(x + w),
            y0: y.min(y + h),
            x1: x.max(x + w),
            y1: y.max(y + h),
        }
    }

    pub fn width(&self) -> f64 {
        self.x1 - self.x0
    }

    pub fn height(&self) -> f64 {
        self.y1 - self.y0
    }

    pub fn is_finite(&self) -> bool {
        self.x0.is_finite() && self.y0.is_finite() && self.x1.is_finite() && self.y1.is_finite()
    }

    /// Zero-area rectangles contain nothing.
    pub fn contains(&self, x: f64, y: f64) -> bool {
        x >= self.x0 && x < self.x1 && y >= self.y0 && y < self.y1
    }

    /// Whether any part lies on the 1280×720 canvas.
    pub fn on_canvas(&self) -> bool {
        self.is_finite() && self.x1 > 0.0 && self.y1 > 0.0 && self.x0 < 1280.0 && self.y0 < 720.0
    }
}

/// A parent link that could not be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Broken;

/// Read access to a Component tree. Every method validates what it
/// returns; `None` / `false` / [`Broken`] mean "cannot be trusted".
pub trait Tree {
    type Node: Copy + PartialEq;
    /// Position relative to the parent.
    fn local(&mut self, n: Self::Node) -> Option<(f64, f64)>;
    fn size(&mut self, n: Self::Node) -> Option<(f64, f64)>;
    /// `Ok(None)` = no parent (root).
    fn parent(&mut self, n: Self::Node) -> Result<Option<Self::Node>, Broken>;
    /// Own enable flag.
    fn enabled(&mut self, n: Self::Node) -> bool;
    /// Enabled and in view as of the last update.
    fn visible(&mut self, n: Self::Node) -> bool;
    /// Number of child slots (bounded by the implementation).
    fn child_count(&mut self, n: Self::Node) -> usize;
    /// Child slot `i`, `None` when the slot fails validation (skipped).
    fn child(&mut self, n: Self::Node, i: usize) -> Option<Self::Node>;
}

/// A per-frame node budget shared by every walk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Budget {
    pub remaining: usize,
    /// Child slots left to inspect.
    pub slots: usize,
    pub truncated: bool,
}

impl Budget {
    pub fn new(nodes: usize) -> Self {
        Self {
            remaining: nodes,
            slots: MAX_SLOTS,
            truncated: false,
        }
    }

    pub fn frame() -> Self {
        Self::new(MAX_NODES)
    }

    fn take(&mut self) -> bool {
        if self.remaining == 0 {
            self.truncated = true;
            return false;
        }
        self.remaining -= 1;
        true
    }
}

/// One node reached by a walk.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Visit<N> {
    pub node: N,
    /// The node it was reached from (`None` for the walk's root).
    pub parent: Option<N>,
    /// Its slot in `parent`'s children (0 for the root).
    pub index: usize,
    pub depth: usize,
    /// Canvas rectangle (world position + size).
    pub rect: Rect,
    pub visible: bool,
}

/// What a child slot yields.
enum Slot<N> {
    /// Invalid, or off-screen and not visible: nothing below it is walked.
    Skip,
    /// Walk the child at this canvas origin.
    Visit(N, (f64, f64)),
    /// The slot budget ran out.
    Stop,
}

fn slot<T: Tree>(
    t: &mut T,
    n: T::Node,
    i: usize,
    origin: (f64, f64),
    budget: &mut Budget,
) -> Slot<T::Node> {
    if budget.remaining == 0 || budget.slots == 0 {
        budget.truncated = true;
        return Slot::Stop;
    }
    budget.slots -= 1;
    let Some(c) = t.child(n, i) else {
        return Slot::Skip;
    };
    let Some((lx, ly)) = t.local(c) else {
        return Slot::Skip;
    };
    let o = (origin.0 + lx, origin.1 + ly);
    if !t.visible(c) {
        if let Some((w, h)) = t.size(c) {
            let r = Rect::from_pos_size(o.0, o.1, w, h);
            if r.is_finite() && !in_view_area(&r) {
                return Slot::Skip;
            }
        }
    }
    Slot::Visit(c, o)
}

/// Absolute (canvas) position: `local` summed up the parent chain.
pub fn world_pos<T: Tree>(t: &mut T, n: T::Node) -> Option<(f64, f64)> {
    let (mut x, mut y) = t.local(n)?;
    let mut cur = n;
    for _ in 0..MAX_DEPTH {
        match t.parent(cur) {
            Ok(None) => return (x.is_finite() && y.is_finite()).then_some((x, y)),
            Ok(Some(p)) => {
                let (px, py) = t.local(p)?;
                x += px;
                y += py;
                cur = p;
            }
            Err(Broken) => return None,
        }
    }
    None
}

/// `[world_pos, world_pos + size]`.
pub fn rect<T: Tree>(t: &mut T, n: T::Node) -> Option<Rect> {
    let (x, y) = world_pos(t, n)?;
    let (w, h) = t.size(n)?;
    let r = Rect::from_pos_size(x, y, w, h);
    r.is_finite().then_some(r)
}

/// Depth-first pre-order walk from `root` (children in order), calling `f`
/// for every node of an enabled subtree. Returns whether the walk was cut
/// short by the budget or the depth bound.
pub fn walk<T: Tree>(
    t: &mut T,
    root: T::Node,
    budget: &mut Budget,
    mut f: impl FnMut(&Visit<T::Node>),
) -> bool {
    let Some((x, y)) = world_pos(t, root) else {
        return false;
    };
    let mut truncated = false;
    walk_rec(t, root, None, 0, 0, (x, y), budget, &mut truncated, &mut f);
    truncated || budget.truncated
}

#[allow(clippy::too_many_arguments)]
fn walk_rec<T: Tree>(
    t: &mut T,
    n: T::Node,
    parent: Option<T::Node>,
    index: usize,
    depth: usize,
    origin: (f64, f64),
    budget: &mut Budget,
    truncated: &mut bool,
    f: &mut impl FnMut(&Visit<T::Node>),
) {
    if depth >= MAX_DEPTH {
        *truncated = true;
        return;
    }
    if !budget.take() || !t.enabled(n) {
        return;
    }
    let Some((w, h)) = t.size(n) else {
        return;
    };
    let r = Rect::from_pos_size(origin.0, origin.1, w, h);
    if !r.is_finite() {
        return;
    }
    let visible = t.visible(n);
    f(&Visit {
        node: n,
        parent,
        index,
        depth,
        rect: r,
        visible,
    });
    for i in 0..t.child_count(n) {
        match slot(t, n, i, origin, budget) {
            Slot::Stop => return,
            Slot::Skip => {}
            Slot::Visit(c, o) => {
                walk_rec(t, c, Some(n), i, depth + 1, o, budget, truncated, f);
            }
        }
    }
}

/// The deepest visible node under `(x, y)` that `accept` takes, searching
/// children before parents and later siblings first.
pub fn hit<T: Tree>(
    t: &mut T,
    root: T::Node,
    p: (f64, f64),
    budget: &mut Budget,
    accept: &impl Fn(T::Node) -> bool,
) -> Option<Visit<T::Node>> {
    let origin = world_pos(t, root)?;
    hit_rec(t, root, None, 0, 0, origin, p, budget, accept)
}

#[allow(clippy::too_many_arguments)]
fn hit_rec<T: Tree>(
    t: &mut T,
    n: T::Node,
    parent: Option<T::Node>,
    index: usize,
    depth: usize,
    origin: (f64, f64),
    p: (f64, f64),
    budget: &mut Budget,
    accept: &impl Fn(T::Node) -> bool,
) -> Option<Visit<T::Node>> {
    if depth >= MAX_DEPTH || !budget.take() || !t.enabled(n) {
        return None;
    }
    let (w, h) = t.size(n)?;
    let r = Rect::from_pos_size(origin.0, origin.1, w, h);
    if !r.is_finite() {
        return None;
    }
    for i in (0..t.child_count(n)).rev() {
        match slot(t, n, i, origin, budget) {
            Slot::Stop => break,
            Slot::Skip => {}
            Slot::Visit(c, o) => {
                if let Some(v) = hit_rec(t, c, Some(n), i, depth + 1, o, p, budget, accept) {
                    return Some(v);
                }
            }
        }
    }
    let visible = t.visible(n);
    (visible && r.contains(p.0, p.1) && accept(n)).then_some(Visit {
        node: n,
        parent,
        index,
        depth,
        rect: r,
        visible,
    })
}

/// Every visible, on-canvas node `accept` takes (walk order), at most
/// `cap` of them.
pub fn collect_visible<T: Tree>(
    t: &mut T,
    root: T::Node,
    budget: &mut Budget,
    cap: usize,
    accept: &impl Fn(T::Node) -> bool,
    out: &mut Vec<Visit<T::Node>>,
) -> bool {
    walk(t, root, budget, |v| {
        if out.len() < cap && v.visible && v.rect.on_canvas() && accept(v.node) {
            out.push(*v);
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone)]
    struct N {
        pos: (f64, f64),
        size: (f64, f64),
        parent: Option<usize>,
        children: Vec<usize>,
        enabled: bool,
        visible: bool,
        broken_parent: bool,
    }

    #[derive(Default)]
    struct T {
        nodes: Vec<N>,
        bad: Vec<usize>,
    }

    impl T {
        fn add(&mut self, parent: Option<usize>, pos: (f64, f64), size: (f64, f64)) -> usize {
            let id = self.nodes.len();
            self.nodes.push(N {
                pos,
                size,
                parent,
                children: Vec::new(),
                enabled: true,
                visible: true,
                broken_parent: false,
            });
            if let Some(p) = parent {
                self.nodes[p].children.push(id);
            }
            id
        }
    }

    impl Tree for T {
        type Node = usize;
        fn local(&mut self, n: usize) -> Option<(f64, f64)> {
            Some(self.nodes.get(n)?.pos)
        }
        fn size(&mut self, n: usize) -> Option<(f64, f64)> {
            Some(self.nodes.get(n)?.size)
        }
        fn parent(&mut self, n: usize) -> Result<Option<usize>, Broken> {
            let node = self.nodes.get(n).ok_or(Broken)?;
            if node.broken_parent {
                return Err(Broken);
            }
            Ok(node.parent)
        }
        fn enabled(&mut self, n: usize) -> bool {
            self.nodes[n].enabled
        }
        fn visible(&mut self, n: usize) -> bool {
            self.nodes[n].visible
        }
        fn child_count(&mut self, n: usize) -> usize {
            self.nodes[n].children.len()
        }
        fn child(&mut self, n: usize, i: usize) -> Option<usize> {
            let c = *self.nodes[n].children.get(i)?;
            (!self.bad.contains(&c)).then_some(c)
        }
    }

    fn all(_: usize) -> bool {
        true
    }

    #[test]
    fn world_pos_sums_the_parent_chain() {
        let mut t = T::default();
        let a = t.add(None, (10.0, 20.0), (1280.0, 720.0));
        let b = t.add(Some(a), (100.0, 5.0), (400.0, 300.0));
        let c = t.add(Some(b), (-3.0, 7.5), (134.0, 190.0));
        assert_eq!(world_pos(&mut t, c), Some((107.0, 32.5)));
        assert_eq!(
            rect(&mut t, c),
            Some(Rect {
                x0: 107.0,
                y0: 32.5,
                x1: 241.0,
                y1: 222.5
            })
        );
    }

    #[test]
    fn world_pos_fails_on_broken_or_cyclic_chains() {
        let mut t = T::default();
        let a = t.add(None, (0.0, 0.0), (10.0, 10.0));
        let b = t.add(Some(a), (1.0, 1.0), (1.0, 1.0));
        t.nodes[a].broken_parent = true;
        assert_eq!(world_pos(&mut t, b), None);
        // A cycle never terminates the climb normally: bounded → None.
        t.nodes[a].broken_parent = false;
        t.nodes[a].parent = Some(b);
        assert_eq!(world_pos(&mut t, b), None);
    }

    #[test]
    fn rect_normalises_negative_sizes_and_half_open_contains() {
        let r = Rect::from_pos_size(10.0, 10.0, -4.0, 6.0);
        assert_eq!((r.x0, r.x1, r.y0, r.y1), (6.0, 10.0, 10.0, 16.0));
        assert!(r.contains(6.0, 10.0));
        assert!(!r.contains(10.0, 12.0));
        assert!(!Rect::from_pos_size(5.0, 5.0, 0.0, 0.0).contains(5.0, 5.0));
        assert!(!Rect::from_pos_size(1290.0, 0.0, 10.0, 10.0).on_canvas());
        assert!(Rect::from_pos_size(-5.0, -5.0, 10.0, 10.0).on_canvas());
    }

    #[test]
    fn walk_is_preorder_and_skips_disabled_subtrees() {
        let mut t = T::default();
        let root = t.add(None, (0.0, 0.0), (1280.0, 720.0));
        let a = t.add(Some(root), (10.0, 0.0), (100.0, 100.0));
        let a1 = t.add(Some(a), (5.0, 5.0), (10.0, 10.0));
        let b = t.add(Some(root), (200.0, 0.0), (100.0, 100.0));
        let _b1 = t.add(Some(b), (5.0, 5.0), (10.0, 10.0));
        t.nodes[b].enabled = false;
        let mut seen = Vec::new();
        let truncated = walk(&mut t, root, &mut Budget::frame(), |v| {
            seen.push((v.node, v.parent, v.index, v.depth))
        });
        assert!(!truncated);
        assert_eq!(
            seen,
            vec![
                (root, None, 0, 0),
                (a, Some(root), 0, 1),
                (a1, Some(a), 0, 2)
            ]
        );
    }

    #[test]
    fn invisible_parents_still_walk_their_children() {
        let mut t = T::default();
        let root = t.add(None, (0.0, 0.0), (0.0, 0.0));
        let c = t.add(Some(root), (50.0, 50.0), (10.0, 10.0));
        t.nodes[root].visible = false;
        let mut out = Vec::new();
        collect_visible(&mut t, root, &mut Budget::frame(), 16, &all, &mut out);
        assert_eq!(out.iter().map(|v| v.node).collect::<Vec<_>>(), vec![c]);
    }

    #[test]
    fn invalid_child_slots_are_skipped() {
        let mut t = T::default();
        let root = t.add(None, (0.0, 0.0), (100.0, 100.0));
        let a = t.add(Some(root), (0.0, 0.0), (10.0, 10.0));
        let b = t.add(Some(root), (0.0, 0.0), (10.0, 10.0));
        t.bad.push(a);
        let mut seen = Vec::new();
        walk(&mut t, root, &mut Budget::frame(), |v| {
            seen.push((v.node, v.index))
        });
        assert_eq!(seen, vec![(root, 0), (b, 1)]);
    }

    #[test]
    fn budget_bounds_the_walk_and_is_shared() {
        let mut t = T::default();
        let root = t.add(None, (0.0, 0.0), (1.0, 1.0));
        for _ in 0..5000 {
            t.add(Some(root), (0.0, 0.0), (1.0, 1.0));
        }
        let mut budget = Budget::frame();
        let mut n = 0;
        assert!(walk(&mut t, root, &mut budget, |_| n += 1));
        assert_eq!(n, MAX_NODES);
        assert!(budget.truncated);
        // A second walk in the same frame gets nothing.
        let mut m = 0;
        assert!(walk(&mut t, root, &mut budget, |_| m += 1));
        assert_eq!(m, 0);
    }

    #[test]
    fn off_screen_items_cost_no_node_visits() {
        // An ALL MUSIC-sized grid: 6000 items stacked downward, items
        // 10..=12 on screen, everything else off screen and not visible.
        let mut t = T::default();
        let root = t.add(None, (0.0, 0.0), (1280.0, 720.0));
        let grid = t.add(Some(root), (439.0, 0.0), (402.0, 720.0));
        let mut cards = Vec::new();
        for i in 0..6000 {
            let y = (i as f64 - 10.0) * 200.0 + 100.0;
            let c = t.add(Some(grid), (0.0, y), (134.0, 190.0));
            t.nodes[c].visible = (10..=12).contains(&i);
            cards.push(c);
        }
        let mut budget = Budget::frame();
        let mut out = Vec::new();
        assert!(!collect_visible(
            &mut t,
            root,
            &mut budget,
            64,
            &all,
            &mut out
        ));
        let got: Vec<usize> = out.iter().map(|v| v.node).collect();
        assert_eq!(got, vec![root, grid, cards[10], cards[11], cards[12]]);
        // Off-screen-but-near items (within the 20% margin) are visits.
        assert!(budget.remaining >= MAX_NODES - 16);
        let only_cards = |n: usize| n > grid;
        let h = hit(
            &mut t,
            root,
            (500.0, 300.0),
            &mut Budget::frame(),
            &only_cards,
        );
        assert_eq!(h.map(|v| (v.node, v.index)), Some((cards[11], 11)));
    }

    #[test]
    fn invisible_on_screen_containers_still_walk_children() {
        let mut t = T::default();
        let root = t.add(None, (0.0, 0.0), (1280.0, 720.0));
        let holder = t.add(Some(root), (100.0, 100.0), (0.0, 0.0));
        t.nodes[holder].visible = false;
        let c = t.add(Some(holder), (10.0, 10.0), (50.0, 50.0));
        let h = hit(&mut t, root, (120.0, 120.0), &mut Budget::frame(), &|n| {
            n == c
        });
        assert_eq!(h.map(|v| v.node), Some(c));
    }

    #[test]
    fn slot_budget_bounds_huge_lists() {
        let mut t = T::default();
        let root = t.add(None, (0.0, 0.0), (1.0, 1.0));
        for _ in 0..(MAX_SLOTS + 10) {
            let c = t.add(Some(root), (5000.0, 0.0), (1.0, 1.0));
            t.nodes[c].visible = false;
        }
        let mut budget = Budget::frame();
        assert!(walk(&mut t, root, &mut budget, |_| {}));
        assert_eq!(budget.slots, 0);
        assert_eq!(budget.remaining, MAX_NODES - 1);
    }

    #[test]
    fn depth_is_bounded() {
        let mut t = T::default();
        let mut cur = t.add(None, (0.0, 0.0), (1.0, 1.0));
        let root = cur;
        for _ in 0..40 {
            cur = t.add(Some(cur), (0.0, 0.0), (1.0, 1.0));
        }
        let mut max = 0;
        assert!(walk(&mut t, root, &mut Budget::frame(), |v| max =
            max.max(v.depth)));
        assert_eq!(max, MAX_DEPTH - 1);
    }

    #[test]
    fn hit_prefers_deepest_then_later_sibling() {
        let mut t = T::default();
        let root = t.add(None, (0.0, 0.0), (1280.0, 720.0));
        let grid = t.add(Some(root), (400.0, 0.0), (400.0, 720.0));
        let c0 = t.add(Some(grid), (0.0, 100.0), (134.0, 190.0));
        let c1 = t.add(Some(grid), (100.0, 100.0), (134.0, 190.0)); // overlaps c0
        let inner = t.add(Some(c1), (10.0, 10.0), (20.0, 20.0));
        let mut b = Budget::frame();
        // Overlap region (x 500..534): the later sibling wins.
        let h = hit(&mut t, root, (520.0, 150.0), &mut b, &all).unwrap();
        assert_eq!((h.node, h.parent, h.index), (c1, Some(grid), 1));
        // Inside c1's child: the deeper node wins.
        let h = hit(&mut t, root, (515.0, 115.0), &mut b, &all).unwrap();
        assert_eq!(h.node, inner);
        // Accept filter: skip the inner node, return its parent card.
        let not_inner = |n: usize| n != inner;
        let h = hit(&mut t, root, (515.0, 115.0), &mut b, &not_inner).unwrap();
        assert_eq!(h.node, c1);
        // Only c0.
        let h = hit(&mut t, root, (420.0, 150.0), &mut b, &all).unwrap();
        assert_eq!((h.node, h.index), (c0, 0));
        // Root takes what no child covers.
        let h = hit(&mut t, root, (10.0, 10.0), &mut b, &all).unwrap();
        assert_eq!(h.node, root);
    }

    #[test]
    fn hit_ignores_invisible_and_disabled_nodes() {
        let mut t = T::default();
        let root = t.add(None, (0.0, 0.0), (100.0, 100.0));
        let a = t.add(Some(root), (0.0, 0.0), (50.0, 50.0));
        let b = t.add(Some(root), (0.0, 0.0), (50.0, 50.0));
        t.nodes[b].visible = false;
        let only_cards = |n: usize| n != root;
        let h = hit(
            &mut t,
            root,
            (10.0, 10.0),
            &mut Budget::frame(),
            &only_cards,
        );
        assert_eq!(h.map(|v| v.node), Some(a));
        t.nodes[a].enabled = false;
        let h = hit(
            &mut t,
            root,
            (10.0, 10.0),
            &mut Budget::frame(),
            &only_cards,
        );
        assert_eq!(h, None);
    }

    #[test]
    fn children_outside_the_parent_rect_are_hit() {
        let mut t = T::default();
        let root = t.add(None, (0.0, 0.0), (10.0, 10.0));
        let c = t.add(Some(root), (300.0, 300.0), (20.0, 20.0));
        let h = hit(&mut t, root, (305.0, 305.0), &mut Budget::frame(), &all);
        assert_eq!(h.map(|v| v.node), Some(c));
    }

    #[test]
    fn collect_caps_and_filters_off_canvas() {
        let mut t = T::default();
        let root = t.add(None, (0.0, 0.0), (1280.0, 720.0));
        for i in 0..10 {
            t.add(Some(root), (i as f64 * 200.0, 0.0), (100.0, 100.0));
        }
        let mut out = Vec::new();
        collect_visible(&mut t, root, &mut Budget::frame(), 100, &all, &mut out);
        // Root + children at x 0..1200 (x 1400+ are off canvas).
        assert_eq!(out.len(), 1 + 7);
        out.clear();
        collect_visible(&mut t, root, &mut Budget::frame(), 3, &all, &mut out);
        assert_eq!(out.len(), 3);
    }
}
