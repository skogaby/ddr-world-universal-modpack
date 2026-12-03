//! Pure resolver chain for `services::ssq_path` — no game or crate
//! dependencies, host-tested via `scripts/validate_stepmania.sh`.
//!
//! A [`Chain`] holds `(priority, resolver)` pairs sorted by ascending
//! priority (stable: equal priorities keep registration order). `resolve`
//! asks each resolver in turn and returns the FIRST `Some`; `None` from
//! every resolver means "let the game's original builder answer". The
//! answer type is generic so the chain can be tested without the game's
//! `Choice` enum.
//!
//! [`BuilderKind`] names which of the two known shapes of that original
//! the build carries (`docs/split_ssq_research.md` §11).

/// `fn(basename bytes, difficulty 0..4) -> Option<answer>`.
pub type Resolver<C> = fn(&[u8], usize) -> Option<C>;

/// The shape of the game's own SSQ path builder — what answers when no
/// resolver does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuilderKind {
    /// ≤ 20260915 (`build_ssq_path`): a hardcoded per-build `repe cmpsb`
    /// split-song table; a `_N` file the table does not list is never named.
    StaticTable,
    /// 20261027+ (`build_ssq_path_v2`): probes `<b>_1..5.ssq` through
    /// `avs_fs_lstat` on the first call per basename, caches the presence
    /// bits for the process lifetime and names the highest present `N ≤ d+1`
    /// (else the unsplit file) — split discovery by file name, built in.
    DiskProbe,
}

impl BuilderKind {
    /// The kind from which signature resolved; the table shape wins if both
    /// did (they never co-exist — the two AOBs are disjoint on every build).
    #[must_use]
    pub fn from_resolved(static_table: bool, disk_probe: bool) -> Option<Self> {
        match (static_table, disk_probe) {
            (true, _) => Some(Self::StaticTable),
            (false, true) => Some(Self::DiskProbe),
            (false, false) => None,
        }
    }

    /// Whether the stock builder already finds `<b>_N.ssq` files on disk
    /// (LayeredFS-visible), i.e. a disk-index resolver is redundant.
    #[must_use]
    pub fn discovers_split_files(self) -> bool {
        matches!(self, Self::DiskProbe)
    }

    /// Short label for the boot log.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::StaticTable => "static split-song table",
            Self::DiskProbe => "disk probe + per-basename cache",
        }
    }
}

/// Ordered resolver list. Cheap to clone (fn pointers), so the live chain
/// is replaced wholesale on each registration and read lock-free.
#[derive(Debug, Clone)]
pub struct Chain<C> {
    entries: Vec<(u8, Resolver<C>)>,
}

impl<C> Default for Chain<C> {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
        }
    }
}

impl<C> Chain<C> {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Insert `resolver` after every entry with priority ≤ `priority`
    /// (ascending order; FIFO among equals).
    pub fn register(&mut self, priority: u8, resolver: Resolver<C>) {
        let pos = self
            .entries
            .iter()
            .position(|(p, _)| *p > priority)
            .unwrap_or(self.entries.len());
        self.entries.insert(pos, (priority, resolver));
    }

    /// First `Some` in priority order; `None` when no resolver answers.
    #[must_use]
    pub fn resolve(&self, basename: &[u8], difficulty: usize) -> Option<C> {
        self.entries
            .iter()
            .find_map(|(_, r)| r(basename, difficulty))
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Registered priorities in chain order (for the install log).
    #[must_use]
    pub fn priorities(&self) -> Vec<u8> {
        self.entries.iter().map(|(p, _)| *p).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answers_a(b: &[u8], _d: usize) -> Option<u8> {
        (b == b"a").then_some(1)
    }
    fn answers_b(b: &[u8], _d: usize) -> Option<u8> {
        (b == b"b").then_some(2)
    }
    fn answers_all(_b: &[u8], d: usize) -> Option<u8> {
        Some(10 + d as u8)
    }
    fn answers_a_late(b: &[u8], _d: usize) -> Option<u8> {
        (b == b"a").then_some(99)
    }

    #[test]
    fn empty_chain_forwards_everything() {
        let c: Chain<u8> = Chain::new();
        assert!(c.is_empty());
        assert_eq!(c.resolve(b"acef", 3), None);
    }

    #[test]
    fn registration_order_is_by_ascending_priority() {
        let mut c = Chain::new();
        c.register(20, answers_all);
        c.register(10, answers_a);
        c.register(15, answers_b);
        assert_eq!(c.priorities(), vec![10, 15, 20]);
        assert_eq!(c.len(), 3);
    }

    #[test]
    fn first_answer_wins() {
        let mut c = Chain::new();
        c.register(20, answers_all);
        c.register(10, answers_a);
        // `a` is answered by the priority-10 resolver even though 20 also would.
        assert_eq!(c.resolve(b"a", 3), Some(1));
        // `b` falls through to the catch-all.
        assert_eq!(c.resolve(b"b", 4), Some(14));
    }

    #[test]
    fn none_from_every_resolver_means_original() {
        let mut c = Chain::new();
        c.register(10, answers_a);
        c.register(20, answers_b);
        assert_eq!(c.resolve(b"a", 0), Some(1));
        assert_eq!(c.resolve(b"b", 0), Some(2));
        assert_eq!(c.resolve(b"zzzz", 0), None);
    }

    #[test]
    fn equal_priorities_keep_registration_order() {
        let mut c = Chain::new();
        c.register(10, answers_a);
        c.register(10, answers_a_late);
        assert_eq!(c.resolve(b"a", 0), Some(1));
        let mut c = Chain::new();
        c.register(10, answers_a_late);
        c.register(10, answers_a);
        assert_eq!(c.resolve(b"a", 0), Some(99));
    }

    #[test]
    fn builder_kind_follows_the_resolved_signature() {
        assert_eq!(
            BuilderKind::from_resolved(true, false),
            Some(BuilderKind::StaticTable)
        );
        assert_eq!(
            BuilderKind::from_resolved(false, true),
            Some(BuilderKind::DiskProbe)
        );
        assert_eq!(
            BuilderKind::from_resolved(true, true),
            Some(BuilderKind::StaticTable)
        );
        assert_eq!(BuilderKind::from_resolved(false, false), None);
    }

    #[test]
    fn only_the_disk_probe_discovers_split_files() {
        assert!(!BuilderKind::StaticTable.discovers_split_files());
        assert!(BuilderKind::DiskProbe.discovers_split_files());
    }

    #[test]
    fn clone_is_an_independent_snapshot() {
        let mut c = Chain::new();
        c.register(10, answers_a);
        let snap = c.clone();
        c.register(5, answers_all);
        assert_eq!(snap.resolve(b"q", 0), None);
        assert_eq!(c.resolve(b"q", 0), Some(10));
    }
}
