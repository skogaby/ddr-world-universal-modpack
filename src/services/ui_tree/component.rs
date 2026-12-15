//! Game-memory access for the UI tree: [`NodeRef`], the resolved class
//! table, and [`GameTree`] — the [`Tree`] implementation the pure
//! algorithms in `walk.rs` run over.
//!
//! Every pointer read out of a game object is probed first ([`Probe`]:
//! committed, readable, non-guard memory, regions cached for one walk) and
//! every node's vtable must lie in gamemdx and either be a resolved class
//! vtable or carry the shared Component `update` (`update_visibility`) in
//! slot 5 — anything else is skipped, never dereferenced further.
//! Game thread only; a `GameTree` lives for one frame.

use crate::core::memory;

use super::classes::UiClass;
use super::walk::{Broken, Tree};

/// A validated Component (or actor) pointer and the vtable seen when it
/// was validated. Re-validated on every use.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct NodeRef {
    ptr: usize,
    vtable: usize,
}

/// Non-Component game objects (sequences, actors) use the same handle.
pub type ObjRef = NodeRef;

/// A handle for an object the caller validated itself (`current_sequence`).
pub(super) fn node_ref(ptr: usize, vtable: usize) -> NodeRef {
    NodeRef { ptr, vtable }
}

impl NodeRef {
    pub fn ptr(&self) -> usize {
        self.ptr
    }

    pub fn vtable(&self) -> usize {
        self.vtable
    }
}

/// Every offset the reader needs (from `SignatureStore`; never hardcoded).
#[derive(Clone, Copy, Debug)]
pub struct Layout {
    pub parent: usize,
    pub children: usize,
    pub pos: usize,
    pub size: usize,
    pub enable: usize,
    pub visible: usize,
    pub name: Option<usize>,
    pub cur_index: Option<usize>,
}

impl Layout {
    /// Bytes of the Component base the reader touches.
    pub fn extent(&self) -> usize {
        [
            self.parent + 8,
            self.children + 16,
            self.pos + 16,
            self.size + 16,
            self.enable + 1,
            self.visible + 1,
            self.name.map_or(0, |n| n + 0x20),
        ]
        .into_iter()
        .max()
        .unwrap_or(0)
    }
}

/// Resolved vtable → class (sorted by vtable).
#[derive(Debug, Default)]
pub struct ClassTable {
    entries: Vec<(usize, UiClass)>,
}

impl ClassTable {
    pub fn new(mut entries: Vec<(usize, UiClass)>) -> Self {
        entries.sort_unstable_by_key(|e| e.0);
        Self { entries }
    }

    pub fn class(&self, vtable: usize) -> Option<UiClass> {
        self.entries
            .binary_search_by_key(&vtable, |e| e.0)
            .ok()
            .and_then(|i| self.entries.get(i))
            .map(|e| e.1)
    }

    pub fn vtable_of(&self, class: UiClass) -> Option<usize> {
        self.entries.iter().find(|e| e.1 == class).map(|e| e.0)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }
}

/// What the reader knows about this build.
pub struct Context {
    pub layout: Layout,
    pub classes: ClassTable,
    /// gamemdx `[base, end)`.
    pub module: (usize, usize),
    /// `Component::update` (primary-vtable slot 5 of most Components).
    pub update_fn: usize,
    /// `CandidatePicker::find_nearest_valid(GridPanel*, i32)` — the game's
    /// own "select child i".
    pub find_nearest_valid: Option<usize>,
    /// MusicPanel `input_ready` byte and wheel `GridPanel*` field.
    pub music_ready: Option<usize>,
    pub music_grid: Option<usize>,
    /// DifficultyPanel `is_active`, FolderPanel input-ready bytes and the
    /// FolderFrame confirm-callback qword (`derive_select_panels`).
    pub difficulty_active: Option<usize>,
    pub folder_ready: Option<usize>,
    pub frame_confirm: Option<usize>,
    /// GridPanel scroll-follow fields (`derive_grid_follow`).
    pub grid_follow: Option<GridFollow>,
    /// InputEventDispatcher `enabled` / `player_enabled[2]` bytes
    /// (`derive_component_keys`).
    pub dispatcher_gates: Option<(usize, usize)>,
    /// FilterPanel input-ready and category-focus bytes
    /// (`derive_filter_panel`).
    pub filter_ready: Option<usize>,
    pub filter_focus: Option<usize>,
    /// SortCard's bottom-bar `shared_ptr<CLayer>` field (`derive_sort_card`).
    pub sort_layer: Option<usize>,
    /// The stage-result screen's layout (`derive_result_screen`).
    pub result: Option<crate::core::signatures::ResultScreenLayout>,
    /// Mode select / the language window (`derive_entry_select`).
    pub mode: Option<crate::core::signatures::ModeSelectLayout>,
    pub language: Option<crate::core::signatures::LanguageWindowLayout>,
    /// Mode select's payment windows (`derive_payment_window`).
    pub payment: Option<crate::core::signatures::PaymentWindowLayout>,
    /// The e-amusement entry windows (`derive_eam_entry`).
    pub eam: Option<crate::core::signatures::EamEntryLayout>,
    /// The options tab's cursor (`derive_option_tab_cursor`).
    pub option_tab: Option<crate::core::signatures::OptionTabCursorLayout>,
}

/// GridPanel scroll-follow field offsets (`SignatureStore::
/// grid_follow_layout`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GridFollow {
    pub follow: usize,
    pub target: usize,
    pub rate: usize,
    pub axis: usize,
    pub offset: usize,
}

/// VirtualQuery calls one walk may make (the regions it caches cover the
/// game heap in a handful of entries; this bounds a pathological tree).
const MAX_QUERIES: usize = 256;
const REGION_SLOTS: usize = 16;

/// Readability probe with a per-walk region cache.
pub struct Probe {
    regions: [(usize, usize); REGION_SLOTS],
    len: usize,
    next: usize,
    queries: usize,
}

impl Probe {
    pub fn new() -> Self {
        Self {
            regions: [(0, 0); REGION_SLOTS],
            len: 0,
            next: 0,
            queries: 0,
        }
    }

    /// Whether `len` bytes at `addr` may be read.
    pub fn ok(&mut self, addr: usize, len: usize) -> bool {
        let Some(end) = addr.checked_add(len) else {
            return false;
        };
        if addr == 0 || len == 0 {
            return false;
        }
        // Most recently inserted region first (walks are local).
        let last = (self.next + REGION_SLOTS - 1) % REGION_SLOTS;
        let (s, e) = self.regions[last];
        if self.len > 0 && addr >= s && end <= e {
            return true;
        }
        if self.regions[..self.len]
            .iter()
            .any(|&(s, e)| addr >= s && end <= e)
        {
            return true;
        }
        if self.queries >= MAX_QUERIES {
            return false;
        }
        self.queries += 1;
        match memory::readable_region(addr as *const u8) {
            Some((s, e)) => {
                self.regions[self.next] = (s, e);
                self.next = (self.next + 1) % REGION_SLOTS;
                self.len = (self.len + 1).min(REGION_SLOTS);
                end <= e || memory::is_readable(addr as *const u8, len)
            }
            None => false,
        }
    }
}

impl Default for Probe {
    fn default() -> Self {
        Self::new()
    }
}

/// One frame's view of the game's Component trees.
pub struct GameTree<'a> {
    pub ctx: &'a Context,
    pub probe: Probe,
    /// The last node's children vector (`child` is called per slot).
    span_cache: Option<(usize, usize, usize)>,
}

/// Child slots read per node (larger vectors are refused as corrupt; the
/// ALL MUSIC wheel holds every song, thousands, as grid children).
pub const MAX_CHILDREN: usize = 0x10000;

impl<'a> GameTree<'a> {
    pub fn new(ctx: &'a Context) -> Self {
        Self {
            ctx,
            probe: Probe::new(),
            span_cache: None,
        }
    }

    fn in_module(&self, p: usize, len: usize) -> bool {
        p >= self.ctx.module.0 && p.saturating_add(len) <= self.ctx.module.1
    }

    /// A qword at `addr` (probed).
    pub fn read_usize(&mut self, addr: usize) -> Option<usize> {
        if addr % 8 != 0 || !self.probe.ok(addr, 8) {
            return None;
        }
        // SAFETY: probed readable just above; game thread.
        Some(unsafe { (addr as *const usize).read() })
    }

    /// Store a finite f64 into a game object (probed writable; 8-aligned).
    pub fn write_f64(&mut self, addr: usize, v: f64) -> bool {
        if !v.is_finite() || addr % 8 != 0 || !memory::is_writable(addr as *const u8, 8) {
            return false;
        }
        // SAFETY: probed committed + writable just above; aligned; game
        // thread (the objects are only touched between the game's updates).
        unsafe { (addr as *mut f64).write(v) };
        true
    }

    /// Store an i32 into a game object (probed writable; 4-aligned).
    pub fn write_i32(&mut self, addr: usize, v: i32) -> bool {
        if addr % 4 != 0 || !memory::is_writable(addr as *const u8, 4) {
            return false;
        }
        // SAFETY: probed committed + writable just above; aligned; game
        // thread (the objects are only touched between the game's updates).
        unsafe { (addr as *mut i32).write(v) };
        true
    }

    pub fn read_f64(&mut self, addr: usize) -> Option<f64> {
        if !self.probe.ok(addr, 8) {
            return None;
        }
        // SAFETY: probed readable.
        let v = unsafe { (addr as *const f64).read_unaligned() };
        v.is_finite().then_some(v)
    }

    pub fn read_u8(&mut self, addr: usize) -> Option<u8> {
        if !self.probe.ok(addr, 1) {
            return None;
        }
        // SAFETY: probed readable.
        Some(unsafe { *(addr as *const u8) })
    }

    pub fn read_i32(&mut self, addr: usize) -> Option<i32> {
        if !self.probe.ok(addr, 4) {
            return None;
        }
        // SAFETY: probed readable.
        Some(unsafe { (addr as *const i32).read_unaligned() })
    }

    /// The class of an object's vtable: a resolved class, `Unknown` for an
    /// unlisted Component (slot 5 = the shared update), or `None`.
    pub fn classify_vtable(&mut self, vt: usize) -> Option<UiClass> {
        if vt % 8 != 0 {
            return None;
        }
        if !self.in_module(vt, 6 * 8) {
            // A vtable synthesized outside the image (custom_options' modpack
            // option rows copy the donor row's slots, slot 5 included):
            // only the shared-update test can classify it.
            let slot5 = self.read_usize(vt + 5 * 8)?;
            return (self.ctx.update_fn != 0
                && self.probe.ok(vt, 6 * 8)
                && slot5 == self.ctx.update_fn)
                .then_some(UiClass::Unknown);
        }
        if let Some(c) = self.ctx.classes.class(vt) {
            return Some(c);
        }
        // SAFETY: inside gamemdx's image (checked above).
        let slot5 = unsafe { ((vt + 5 * 8) as *const usize).read_unaligned() };
        (slot5 == self.ctx.update_fn).then_some(UiClass::Unknown)
    }

    /// Validate `ptr` as a game object: readable for `len`, vtable
    /// classified.
    pub fn object(&mut self, ptr: usize, len: usize) -> Option<(NodeRef, UiClass)> {
        if ptr == 0 || ptr % 8 != 0 || !self.probe.ok(ptr, len.max(8)) {
            return None;
        }
        let vt = self.read_usize(ptr)?;
        let class = self.classify_vtable(vt)?;
        Some((NodeRef { ptr, vtable: vt }, class))
    }

    /// Validate `ptr` as a Component.
    pub fn component(&mut self, ptr: usize) -> Option<NodeRef> {
        let extent = self.ctx.layout.extent();
        match self.object(ptr, extent)? {
            (n, c) if c.is_component() => Some(n),
            _ => None,
        }
    }

    /// Re-validate a handle from an earlier frame (same vtable).
    pub fn revalidate(&mut self, n: NodeRef) -> bool {
        self.component(n.ptr).is_some_and(|m| m.vtable == n.vtable)
    }

    pub fn class(&mut self, n: NodeRef) -> UiClass {
        self.classify_vtable(n.vtable).unwrap_or(UiClass::Unknown)
    }

    /// `GridPanel::cur_index`.
    pub fn grid_cur_index(&mut self, grid: NodeRef) -> Option<usize> {
        let off = self.ctx.layout.cur_index?;
        if self.class(grid) != UiClass::GridPanel {
            return None;
        }
        usize::try_from(self.read_i32(grid.ptr + off)?).ok()
    }

    /// The Component's name (MSVC `std::string`), ≤ 48 bytes, printable
    /// ASCII only.
    pub fn name(&mut self, n: NodeRef) -> Option<String> {
        let off = self.ctx.layout.name?;
        let s = n.ptr + off;
        let size = self.read_usize(s + 0x10)?;
        let cap = self.read_usize(s + 0x18)?;
        if size == 0 || size > cap || cap > 0x1000_0000 {
            return None;
        }
        let data = if cap >= 16 { self.read_usize(s)? } else { s };
        let len = size.min(48);
        if !self.probe.ok(data, len) {
            return None;
        }
        // SAFETY: probed readable.
        let bytes = unsafe { std::slice::from_raw_parts(data as *const u8, len) };
        bytes
            .iter()
            .all(|b| b.is_ascii_graphic() || *b == b' ')
            .then(|| String::from_utf8_lossy(bytes).into_owned())
    }

    fn children_span(&mut self, n: NodeRef) -> Option<(usize, usize)> {
        if let Some((p, begin, count)) = self.span_cache {
            if p == n.ptr {
                return Some((begin, count));
            }
        }
        let span = self.read_children_span(n);
        self.span_cache = span.map(|(b, c)| (n.ptr, b, c));
        span
    }

    fn read_children_span(&mut self, n: NodeRef) -> Option<(usize, usize)> {
        let at = n.ptr + self.ctx.layout.children;
        let begin = self.read_usize(at)?;
        let end = self.read_usize(at + 8)?;
        if begin == 0 || end < begin || (end - begin) % 8 != 0 {
            return None;
        }
        let count = (end - begin) / 8;
        (count <= MAX_CHILDREN && self.probe.ok(begin, end - begin)).then_some((begin, count))
    }
}

impl Tree for GameTree<'_> {
    type Node = NodeRef;

    fn local(&mut self, n: NodeRef) -> Option<(f64, f64)> {
        let at = n.ptr + self.ctx.layout.pos;
        Some((self.read_f64(at)?, self.read_f64(at + 8)?))
    }

    fn size(&mut self, n: NodeRef) -> Option<(f64, f64)> {
        let at = n.ptr + self.ctx.layout.size;
        Some((self.read_f64(at)?, self.read_f64(at + 8)?))
    }

    fn parent(&mut self, n: NodeRef) -> Result<Option<NodeRef>, Broken> {
        let p = self
            .read_usize(n.ptr + self.ctx.layout.parent)
            .ok_or(Broken)?;
        if p == 0 {
            return Ok(None);
        }
        self.component(p).map(Some).ok_or(Broken)
    }

    fn enabled(&mut self, n: NodeRef) -> bool {
        self.read_u8(n.ptr + self.ctx.layout.enable)
            .is_some_and(|v| v != 0)
    }

    fn visible(&mut self, n: NodeRef) -> bool {
        self.read_u8(n.ptr + self.ctx.layout.visible)
            .is_some_and(|v| v != 0)
    }

    fn child_count(&mut self, n: NodeRef) -> usize {
        self.children_span(n).map_or(0, |(_, c)| c)
    }

    fn child(&mut self, n: NodeRef, i: usize) -> Option<NodeRef> {
        let (begin, count) = self.children_span(n)?;
        if i >= count {
            return None;
        }
        let p = self.read_usize(begin + i * 8)?;
        self.component(p)
    }
}
