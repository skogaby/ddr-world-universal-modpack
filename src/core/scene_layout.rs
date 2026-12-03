//! Canonical scene numbering vs. the running build's `createNextSequence`
//! switch — pure (no `crate::` imports; `scripts/validate_scene_layout.sh`
//! runs the tests with a bare `rustc --test`, and the offline signature
//! harness mounts it next to `signatures.rs`).
//!
//! ## Why
//!
//! `TransitionSequence::createNextSequence(id)` builds the next scene with
//! a `switch` on the 1-indexed scene id, and Konami renumbers that switch
//! whenever a scene is added or removed: 20260721 inserted one scene above
//! 38 (20250805 / 20260224 have 58 cases, 20260721–20261027 have 59), and
//! 20261124 removed all three `SelectMusicTerminateSequence` cases (26, 48,
//! 50), shifting GAMEPLAY from 28 to 27 (56 cases). Every mod compares
//! against the `types::scenes::scene` constants, so the crate speaks one
//! **canonical** numbering — the 20260721–20261027 one, recorded in
//! [`CANONICAL`] — and `services::scene_manager` translates at the hook
//! boundary with the [`SceneLayout`] derived here.
//!
//! ## Derivation
//!
//! `SignatureStore::derive_scene_layout` decodes the switch's jump table
//! and fingerprints every case as the set of `*Sequence` classes it builds:
//! the RTTI names of the vftables the case's own code LEAs, plus those LEA'd
//! in the first 0x180 bytes of every function it CALLs (the sequence
//! ctors). [`SceneLayout::derive`] then aligns those fingerprints against
//! [`CANONICAL`] (an LCS-style DP over Jaccard similarity, ≥ 0.5 to pair),
//! pairs equal-length unmatched runs between two anchors positionally (the
//! empty-fingerprint cases that build no sequence class of their own), and
//! refuses the result unless SONG_SELECT and GAMEPLAY aligned exactly.
//!
//! Canonical scenes with no case on the running build are *absent*
//! ([`SceneLayout::raw_of`] = `None`: a redirect or `finish` into one is
//! impossible); raw cases with no canonical slot surface as
//! `UNMAPPED_BASE + raw` so they can never collide with a canonical id.
//!
//! [`CANONICAL`] is the 20260915 build's fingerprint list (generated from
//! the binary; 20260721 / 20260825 / 20261027 fingerprint identically). It
//! only needs regenerating if the canonical numbering itself is redefined.

/// Number of scenes in the canonical numbering (0-indexed 0..=58).
pub const CANONICAL_COUNT: usize = 59;

/// Base of the ids given to raw scenes the canonical numbering has no slot
/// for (`UNMAPPED_BASE + raw`).
pub const UNMAPPED_BASE: i32 = 1000;

/// Similarity (per mille) a case pair needs to be aligned.
const MATCH_THRESHOLD: u32 = 500;

/// Canonical scenes that must align EXACTLY for a derived layout to be
/// trusted: SONG_SELECT (`SelectMusicSequence`) and GAMEPLAY
/// (`DancePlaySequence`), the two scenes nearly every mod gates on.
const PINNED: [usize; 2] = [25, 28];

/// A derived layout must place at least this many canonical scenes.
const MIN_MAPPED: usize = CANONICAL_COUNT * 3 / 4;

/// Per-case `*Sequence` class fingerprints of the canonical numbering
/// (20260915 `createNextSequence`, 0-indexed), as produced by
/// [`class_token`].
pub static CANONICAL: [&[&str]; 59] = [
    /*  0 */ &["ResetSequence@?A@sequence@@"],
    /*  1 */
    &[
        "?$Entryable@VWarningSequence@demo@sequence@@$00@demo@sequence@@",
        "LoadingSequence@?A@sequence@@",
        "WaitSequence@?A@sequence@@",
        "WarningSequence@demo@sequence@@",
    ],
    /*  2 */ &["LoadingSequence@?A@sequence@@"],
    /*  3 */
    &[
        "LoadingSequence@?A@sequence@@",
        "WaitSequence@?A@sequence@@",
    ],
    /*  4 */ &[],
    /*  5 */ &["LoadCommonEventSequence@network@sequence@@"],
    /*  6 */ &["LoadingSequence@?A@sequence@@"],
    /*  7 */
    &[
        "?$Entryable@VWarningSequence@demo@sequence@@$00@demo@sequence@@",
        "WarningSequence@demo@sequence@@",
    ],
    /*  8 */ &["SimpleLogoSequence@demo@sequence@@"],
    /*  9 */
    &[
        "BemaniLogoSequence@demo@sequence@@",
        "SimpleLogoSequence@demo@sequence@@",
    ],
    /* 10 */ &["SimpleLogoSequence@demo@sequence@@"],
    /* 11 */
    &[
        "RsaLogoSequence@demo@sequence@@",
        "SimpleLogoSequence@demo@sequence@@",
    ],
    /* 12 */
    &[
        "?$Entryable@VLicenseSequence@demo@sequence@@$00@demo@sequence@@",
        "LicenseSequence@demo@sequence@@",
    ],
    /* 13 */
    &[
        "AnniversaryLogoSequence@demo@sequence@@",
        "SimpleLogoSequence@demo@sequence@@",
    ],
    /* 14 */
    &[
        "?$Entryable@VTitleSequence@demo@sequence@@$0A@@demo@sequence@@",
        "TitleSequence@demo@sequence@@",
    ],
    /* 15 */ &["HowToPlaySequence@demo@sequence@@"],
    /* 16 */
    &[
        "?$Entryable@VDemoPlaySequence@demo@sequence@@$00@demo@sequence@@",
        "DemoPlaySequence@demo@sequence@@",
    ],
    /* 17 */ &[],
    /* 18 */ &["LoadingSequence@?A@sequence@@"],
    /* 19 */
    &[
        "?$Entryable@VWarningSequence@demo@sequence@@$00@demo@sequence@@",
        "EAmEntryRootSequence@entry@sequence@@",
        "WarningSequence@demo@sequence@@",
    ],
    /* 20 */
    &[
        "?$Entryable@VWarningSequence@demo@sequence@@$00@demo@sequence@@",
        "SelectStyleSequence@entry@sequence@@",
        "WarningSequence@demo@sequence@@",
    ],
    /* 21 */ &["CautionSequence@entry@sequence@@"],
    /* 22 */ &["LoadingSequence@?A@sequence@@"],
    /* 23 */ &["HowToPlaySequence@demo@sequence@@"],
    /* 24 */ &["LoadingSequence@?A@sequence@@"],
    /* 25 */ &["SelectMusicSequence@selectmusic@sequence@@"],
    /* 26 */ &["SelectMusicTerminateSequence@selectmusic@sequence@@"],
    /* 27 */ &["LoadingSequence@?A@sequence@@"],
    /* 28 */ &["DancePlaySequence@dance@sequence@@"],
    /* 29 */ &[],
    /* 30 */
    &[
        "?$Entryable@VWarningSequence@demo@sequence@@$00@demo@sequence@@",
        "ResultSequence@result@sequence@@",
        "WarningSequence@demo@sequence@@",
    ],
    /* 31 */
    &[
        "LoadingSequence@?A@sequence@@",
        "WaitSequence@?A@sequence@@",
    ],
    /* 32 */ &["TotalResultSequence@result@sequence@@"],
    /* 33 */ &[],
    /* 34 */
    &[
        "?$Entryable@VWarningSequence@demo@sequence@@$00@demo@sequence@@",
        "EAmExitRootSequence@entry@sequence@@",
        "WarningSequence@demo@sequence@@",
    ],
    /* 35 */
    &[
        "?$Entryable@VWarningSequence@demo@sequence@@$00@demo@sequence@@",
        "GameOverSequence@sequence@@",
        "WarningSequence@demo@sequence@@",
    ],
    /* 36 */ &["LoadingSequence@?A@sequence@@"],
    /* 37 */
    &[
        "?$Entryable@VAdvertiseSequence@demo@sequence@@$00@demo@sequence@@",
        "AdvertiseSequence@demo@sequence@@",
    ],
    /* 38 */
    &[
        "LoadingSequence@?A@sequence@@",
        "WaitSequence@?A@sequence@@",
    ],
    /* 39 */ &[],
    /* 40 */
    &[
        "?$Entryable@VWarningSequence@demo@sequence@@$00@demo@sequence@@",
        "BreakTimeSequence@dance@sequence@@",
        "WarningSequence@demo@sequence@@",
    ],
    /* 41 */ &["LoadingSequence@?A@sequence@@"],
    /* 42 */
    &[
        "?$Entryable@VWarningSequence@demo@sequence@@$00@demo@sequence@@",
        "PreEntrySequence@entry@sequence@@",
        "WarningSequence@demo@sequence@@",
    ],
    /* 43 */ &[],
    /* 44 */ &["TalentMeasurementSequence@dance@sequence@@"],
    /* 45 */ &["MatchingCautionSequence@entry@sequence@@"],
    /* 46 */ &[],
    /* 47 */ &["SelectMusicSequence@selectmusic@sequence@@"],
    /* 48 */ &["SelectMusicTerminateSequence@selectmusic@sequence@@"],
    /* 49 */ &["SelectMusicSequence@selectmusic@sequence@@"],
    /* 50 */ &["SelectMusicTerminateSequence@selectmusic@sequence@@"],
    /* 51 */ &["LoadingSequence@?A@sequence@@"],
    /* 52 */ &["MatchingDancePlaySequence@dance@sequence@@"],
    /* 53 */
    &[
        "?$Entryable@VWarningSequence@demo@sequence@@$00@demo@sequence@@",
        "LoadingSequence@?A@sequence@@",
        "WarningSequence@demo@sequence@@",
    ],
    /* 54 */ &["ResultSequence@result@sequence@@"],
    /* 55 */
    &[
        "LoadingSequence@?A@sequence@@",
        "WaitSequence@?A@sequence@@",
    ],
    /* 56 */ &["TotalResultSequence@result@sequence@@"],
    /* 57 */ &["LoadingSequence@?A@sequence@@"],
    /* 58 */ &["MatchingCautionSequence@entry@sequence@@"],
];

/// The fingerprint token for an MSVC RTTI type name (`.?AVName@ns@@`), or
/// `None` when the class is not a scene-identifying `*Sequence` (the
/// `agcs::` framework bases are excluded). Anonymous-namespace hashes
/// (`?A0x1234abcd`) differ between builds and are normalised to `?A`.
pub fn class_token(rtti_name: &str) -> Option<String> {
    let name = rtti_name
        .strip_prefix(".?AV")
        .or_else(|| rtti_name.strip_prefix(".?AU"))?;
    let mut out = String::with_capacity(name.len());
    let mut rest = name;
    while let Some(pos) = rest.find("?A0x") {
        out.push_str(&rest[..pos]);
        out.push_str("?A");
        let tail = &rest[pos + 4..];
        let hex_len = tail
            .find(|c: char| !c.is_ascii_hexdigit())
            .unwrap_or(tail.len());
        rest = &tail[hex_len..];
    }
    out.push_str(rest);
    if !out.contains("Sequence") || out.contains("@agcs@") {
        return None;
    }
    Some(out)
}

/// Jaccard similarity of two token sets, per mille (two empty sets: 1000).
fn similarity<A: AsRef<str>, B: AsRef<str>>(a: &[A], b: &[B]) -> u32 {
    if a.is_empty() && b.is_empty() {
        return 1000;
    }
    let shared = a
        .iter()
        .filter(|x| b.iter().any(|y| y.as_ref() == x.as_ref()))
        .count();
    let union = a.len() + b.len() - shared;
    if union == 0 {
        return 1000;
    }
    (shared * 1000 / union) as u32
}

/// Raw-case ↔ canonical-scene map for one build.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SceneLayout {
    raw_to_canonical: Vec<Option<u8>>,
    canonical_to_raw: [Option<u8>; CANONICAL_COUNT],
    /// Pairs whose fingerprints matched exactly.
    pub exact: usize,
    /// Pairs aligned on a partial (≥ 0.5) fingerprint match.
    pub fuzzy: usize,
    /// Pairs placed positionally between two anchors.
    pub filled: usize,
}

impl SceneLayout {
    /// The canonical numbering itself (the game's ids pass through) — the
    /// fallback when no layout could be derived.
    pub fn identity() -> Self {
        let mut canonical_to_raw = [None; CANONICAL_COUNT];
        for (i, slot) in canonical_to_raw.iter_mut().enumerate() {
            *slot = Some(i as u8);
        }
        Self {
            raw_to_canonical: (0..CANONICAL_COUNT).map(|i| Some(i as u8)).collect(),
            canonical_to_raw,
            exact: CANONICAL_COUNT,
            fuzzy: 0,
            filled: 0,
        }
    }

    /// Align a build's per-case fingerprints (0-indexed switch order)
    /// against [`CANONICAL`]. `Err` names why the result is untrustworthy.
    pub fn derive<S: AsRef<str>>(cases: &[Vec<S>]) -> Result<Self, String> {
        Self::derive_against(&CANONICAL, cases)
    }

    fn derive_against<C: AsRef<str>, S: AsRef<str>>(
        canonical: &[&[C]],
        cases: &[Vec<S>],
    ) -> Result<Self, String> {
        let n = canonical.len();
        let m = cases.len();
        if n != CANONICAL_COUNT {
            return Err(format!("canonical table has {} entries", n));
        }
        if m == 0 || m > u8::MAX as usize {
            return Err(format!("implausible case count {}", m));
        }
        let sim = |i: usize, j: usize| similarity(canonical[i], cases[j].as_slice());

        // best[i][j] = best total similarity aligning canonical[i..] with
        // cases[j..]; a pair contributes only at >= MATCH_THRESHOLD.
        let mut best = vec![vec![0u32; m + 1]; n + 1];
        for i in (0..n).rev() {
            for j in (0..m).rev() {
                let mut b = best[i + 1][j].max(best[i][j + 1]);
                let s = sim(i, j);
                if s >= MATCH_THRESHOLD {
                    b = b.max(s + best[i + 1][j + 1]);
                }
                best[i][j] = b;
            }
        }

        // Traceback, preferring a pair, then skipping a canonical scene,
        // then skipping a raw case.
        let mut pairs: Vec<(usize, usize, u32)> = Vec::new();
        let (mut i, mut j) = (0, 0);
        while i < n && j < m {
            let s = sim(i, j);
            if s >= MATCH_THRESHOLD && best[i][j] == s + best[i + 1][j + 1] {
                pairs.push((i, j, s));
                i += 1;
                j += 1;
            } else if best[i][j] == best[i + 1][j] {
                i += 1;
            } else {
                j += 1;
            }
        }

        let mut canonical_to_raw = [None; CANONICAL_COUNT];
        let mut raw_to_canonical = vec![None; m];
        let (mut exact, mut fuzzy, mut filled) = (0, 0, 0);
        for &(ci, rj, s) in &pairs {
            canonical_to_raw[ci] = Some(rj as u8);
            raw_to_canonical[rj] = Some(ci as u8);
            if s == 1000 {
                exact += 1;
            } else {
                fuzzy += 1;
            }
        }

        // Positional fill: an unmatched canonical run and an unmatched raw
        // run of the same length between the same two anchors (or a list
        // end) are the same scenes — typically cases that build no
        // sequence class of their own, whose empty fingerprints the DP
        // could not tie to a side.
        let mut anchors: Vec<(isize, isize)> = vec![(-1, -1)];
        anchors.extend(pairs.iter().map(|&(ci, rj, _)| (ci as isize, rj as isize)));
        anchors.push((n as isize, m as isize));
        for w in anchors.windows(2) {
            let ((ci0, rj0), (ci1, rj1)) = (w[0], w[1]);
            let run = ci1 - ci0 - 1;
            if run > 0 && run == rj1 - rj0 - 1 {
                for k in 1..=run {
                    let (ci, rj) = ((ci0 + k) as usize, (rj0 + k) as usize);
                    canonical_to_raw[ci] = Some(rj as u8);
                    raw_to_canonical[rj] = Some(ci as u8);
                    filled += 1;
                }
            }
        }

        for &pin in &PINNED {
            let aligned_exactly = pairs.iter().any(|&(ci, _, s)| ci == pin && s == 1000);
            if !aligned_exactly {
                return Err(format!("anchor scene {} did not align exactly", pin));
            }
        }
        let mapped = canonical_to_raw.iter().filter(|r| r.is_some()).count();
        if mapped < MIN_MAPPED {
            return Err(format!(
                "only {} of {} canonical scenes aligned",
                mapped, CANONICAL_COUNT
            ));
        }

        Ok(Self {
            raw_to_canonical,
            canonical_to_raw,
            exact,
            fuzzy,
            filled,
        })
    }

    /// Number of `createNextSequence` cases on this build.
    pub fn raw_count(&self) -> usize {
        self.raw_to_canonical.len()
    }

    /// The canonical id of the game's 0-indexed `raw` scene id. Negative
    /// ids (the "no scene yet" -1) pass through; a case with no canonical
    /// slot, or an id beyond the switch, becomes `UNMAPPED_BASE + raw`.
    pub fn canonical_of(&self, raw: i32) -> i32 {
        if raw < 0 {
            return raw;
        }
        match self.raw_to_canonical.get(raw as usize) {
            Some(Some(c)) => *c as i32,
            _ => UNMAPPED_BASE + raw,
        }
    }

    /// The game's 0-indexed id of `canonical`, or `None` when that scene
    /// does not exist on this build. `UNMAPPED_BASE + raw` ids map back to
    /// `raw`.
    pub fn raw_of(&self, canonical: i32) -> Option<i32> {
        if canonical >= UNMAPPED_BASE {
            let raw = canonical - UNMAPPED_BASE;
            return (raw >= 0 && (raw as usize) < self.raw_count()).then_some(raw);
        }
        if canonical < 0 {
            return None;
        }
        self.canonical_to_raw
            .get(canonical as usize)
            .copied()
            .flatten()
            .map(|r| r as i32)
    }

    /// True when the game's ids ARE the canonical ids.
    pub fn is_identity(&self) -> bool {
        self.raw_count() == CANONICAL_COUNT
            && (0..CANONICAL_COUNT).all(|i| self.canonical_to_raw[i] == Some(i as u8))
    }

    /// Canonical scenes with no case on this build.
    pub fn absent_canonical(&self) -> Vec<usize> {
        (0..CANONICAL_COUNT)
            .filter(|&i| self.canonical_to_raw[i].is_none())
            .collect()
    }

    /// Raw cases with no canonical slot.
    pub fn unmapped_raw(&self) -> Vec<usize> {
        (0..self.raw_count())
            .filter(|&j| self.raw_to_canonical[j].is_none())
            .collect()
    }

    /// One-line description for the boot log: the raw − canonical shift
    /// per contiguous canonical range, plus absent / unmapped ids.
    pub fn describe(&self) -> String {
        let mut ranges: Vec<String> = Vec::new();
        let mut run: Option<(usize, usize, i32)> = None;
        for c in 0..CANONICAL_COUNT {
            let shift = self.canonical_to_raw[c].map(|r| r as i32 - c as i32);
            match (run, shift) {
                (Some((start, end, s)), Some(d)) if d == s && end + 1 == c => {
                    run = Some((start, c, s));
                }
                (prev, cur) => {
                    if let Some((start, end, s)) = prev {
                        ranges.push(format_range(start, end, s));
                    }
                    run = cur.map(|d| (c, c, d));
                }
            }
        }
        if let Some((start, end, s)) = run {
            ranges.push(format_range(start, end, s));
        }
        format!(
            "{} cases; canonical {}; absent canonical {:?}; unmapped raw {:?}; {} exact / {} fuzzy / {} filled",
            self.raw_count(),
            ranges.join(", "),
            self.absent_canonical(),
            self.unmapped_raw(),
            self.exact,
            self.fuzzy,
            self.filled
        )
    }
}

fn format_range(start: usize, end: usize, shift: i32) -> String {
    let span = if start == end {
        format!("{}", start)
    } else {
        format!("{}..={}", start, end)
    };
    format!("{} {:+}", span, shift)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn owned(table: &[&[&str]]) -> Vec<Vec<String>> {
        table
            .iter()
            .map(|t| t.iter().map(|s| s.to_string()).collect())
            .collect()
    }

    #[test]
    fn canonical_build_is_identity() {
        let layout = SceneLayout::derive(&owned(&CANONICAL)).unwrap();
        assert!(layout.is_identity());
        assert_eq!(layout, SceneLayout::identity());
        assert_eq!(layout.exact, CANONICAL_COUNT);
    }

    #[test]
    fn build_20261124_drops_the_terminate_scenes() {
        let layout = SceneLayout::derive(&owned(&BUILD_20261124)).unwrap();
        assert_eq!(layout.raw_count(), 56);
        assert_eq!(layout.absent_canonical(), vec![26, 48, 50]);
        assert!(layout.unmapped_raw().is_empty());
        // SONG_SELECT unchanged, the stage loader / GAMEPLAY / post-song
        // scenes one lower, the matching tail three lower.
        assert_eq!(layout.raw_of(25), Some(25));
        assert_eq!(layout.raw_of(26), None);
        assert_eq!(layout.raw_of(27), Some(26));
        assert_eq!(layout.raw_of(28), Some(27));
        assert_eq!(layout.raw_of(29), Some(28));
        assert_eq!(layout.raw_of(34), Some(33));
        assert_eq!(layout.raw_of(42), Some(41));
        assert_eq!(layout.raw_of(49), Some(47));
        assert_eq!(layout.raw_of(58), Some(55));
        assert_eq!(layout.canonical_of(27), 28);
        assert_eq!(layout.canonical_of(40), 41);
        assert_eq!(layout.canonical_of(-1), -1);
        assert_eq!(layout.canonical_of(56), UNMAPPED_BASE + 56);
        assert_eq!(layout.raw_of(UNMAPPED_BASE + 3), Some(3));
        assert_eq!(layout.raw_of(UNMAPPED_BASE + 56), None);
    }

    #[test]
    fn build_20250805_lacks_the_20260721_scene() {
        let layout = SceneLayout::derive(&owned(&BUILD_20250805)).unwrap();
        assert_eq!(layout.raw_count(), 58);
        assert_eq!(layout.absent_canonical(), vec![39]);
        assert!(layout.unmapped_raw().is_empty());
        for c in 0..=38 {
            assert_eq!(layout.raw_of(c), Some(c), "canonical {}", c);
        }
        for c in 40..=58 {
            assert_eq!(layout.raw_of(c), Some(c - 1), "canonical {}", c);
        }
        // The empty-fingerprint post-song loader is placed by the fill.
        assert!(layout.filled > 0);
    }

    #[test]
    fn round_trips() {
        for layout in [
            SceneLayout::derive(&owned(&BUILD_20261124)).unwrap(),
            SceneLayout::derive(&owned(&BUILD_20250805)).unwrap(),
            SceneLayout::identity(),
        ] {
            for raw in 0..layout.raw_count() as i32 {
                assert_eq!(layout.raw_of(layout.canonical_of(raw)), Some(raw));
            }
        }
    }

    #[test]
    fn an_unknown_inserted_scene_stays_unmapped() {
        let mut cases = owned(&CANONICAL);
        cases.insert(30, vec!["BrandNewSequence@dance@sequence@@".to_string()]);
        let layout = SceneLayout::derive(&cases).unwrap();
        assert_eq!(layout.unmapped_raw(), vec![30]);
        assert_eq!(layout.canonical_of(30), UNMAPPED_BASE + 30);
        assert_eq!(layout.raw_of(28), Some(28));
        assert_eq!(layout.raw_of(30), Some(31));
        assert!(layout.absent_canonical().is_empty());
    }

    #[test]
    fn missing_anchor_is_refused() {
        let mut cases = owned(&CANONICAL);
        cases[28] = vec!["SomethingElseSequence@dance@sequence@@".to_string()];
        assert!(SceneLayout::derive(&cases).is_err());
        assert!(SceneLayout::derive(&Vec::<Vec<String>>::new()).is_err());
    }

    #[test]
    fn describe_names_the_shifts() {
        let layout = SceneLayout::derive(&owned(&BUILD_20261124)).unwrap();
        let d = layout.describe();
        assert!(d.contains("0..=25 +0"), "{}", d);
        assert!(d.contains("27..=47 -1"), "{}", d);
        assert!(d.contains("49 -2"), "{}", d);
        assert!(d.contains("51..=58 -3"), "{}", d);
        assert!(d.contains("absent canonical [26, 48, 50]"), "{}", d);
    }

    #[test]
    fn class_tokens() {
        assert_eq!(
            class_token(".?AVSelectMusicSequence@selectmusic@sequence@@").as_deref(),
            Some("SelectMusicSequence@selectmusic@sequence@@")
        );
        assert_eq!(
            class_token(".?AVLoadingSequence@?A0x215f3e21@sequence@@").as_deref(),
            Some("LoadingSequence@?A@sequence@@")
        );
        assert_eq!(class_token(".?AVSequence@agcs@@"), None);
        assert_eq!(class_token(".?AVFadeActor@fade@common@sequence@@"), None);
        assert_eq!(class_token("SelectMusicSequence"), None);
    }

    // 20261124 / 20250805 per-case fingerprints, generated from the
    // binaries with the same extraction `derive_scene_layout` runs.
    static BUILD_20261124: [&[&str]; 56] = [
        /*  0 */ &["ResetSequence@?A@sequence@@"],
        /*  1 */
        &[
            "?$Entryable@VWarningSequence@demo@sequence@@$00@demo@sequence@@",
            "LoadingSequence@?A@sequence@@",
            "WaitSequence@?A@sequence@@",
            "WarningSequence@demo@sequence@@",
        ],
        /*  2 */ &["LoadingSequence@?A@sequence@@"],
        /*  3 */
        &[
            "LoadingSequence@?A@sequence@@",
            "WaitSequence@?A@sequence@@",
        ],
        /*  4 */ &[],
        /*  5 */ &["LoadCommonEventSequence@network@sequence@@"],
        /*  6 */ &["LoadingSequence@?A@sequence@@"],
        /*  7 */
        &[
            "?$Entryable@VWarningSequence@demo@sequence@@$00@demo@sequence@@",
            "WarningSequence@demo@sequence@@",
        ],
        /*  8 */ &["SimpleLogoSequence@demo@sequence@@"],
        /*  9 */
        &[
            "BemaniLogoSequence@demo@sequence@@",
            "SimpleLogoSequence@demo@sequence@@",
        ],
        /* 10 */ &["SimpleLogoSequence@demo@sequence@@"],
        /* 11 */
        &[
            "RsaLogoSequence@demo@sequence@@",
            "SimpleLogoSequence@demo@sequence@@",
        ],
        /* 12 */
        &[
            "?$Entryable@VLicenseSequence@demo@sequence@@$00@demo@sequence@@",
            "LicenseSequence@demo@sequence@@",
        ],
        /* 13 */
        &[
            "AnniversaryLogoSequence@demo@sequence@@",
            "SimpleLogoSequence@demo@sequence@@",
        ],
        /* 14 */
        &[
            "?$Entryable@VTitleSequence@demo@sequence@@$0A@@demo@sequence@@",
            "TitleSequence@demo@sequence@@",
        ],
        /* 15 */ &["HowToPlaySequence@demo@sequence@@"],
        /* 16 */
        &[
            "?$Entryable@VDemoPlaySequence@demo@sequence@@$00@demo@sequence@@",
            "DemoPlaySequence@demo@sequence@@",
        ],
        /* 17 */ &[],
        /* 18 */ &["LoadingSequence@?A@sequence@@"],
        /* 19 */
        &[
            "?$Entryable@VWarningSequence@demo@sequence@@$00@demo@sequence@@",
            "EAmEntryRootSequence@entry@sequence@@",
            "WarningSequence@demo@sequence@@",
        ],
        /* 20 */
        &[
            "?$Entryable@VWarningSequence@demo@sequence@@$00@demo@sequence@@",
            "SelectStyleSequence@entry@sequence@@",
            "WarningSequence@demo@sequence@@",
        ],
        /* 21 */ &["CautionSequence@entry@sequence@@"],
        /* 22 */ &["LoadingSequence@?A@sequence@@"],
        /* 23 */ &["HowToPlaySequence@demo@sequence@@"],
        /* 24 */ &["LoadingSequence@?A@sequence@@"],
        /* 25 */ &["SelectMusicSequence@selectmusic@sequence@@"],
        /* 26 */ &["LoadingSequence@?A@sequence@@"],
        /* 27 */ &["DancePlaySequence@dance@sequence@@"],
        /* 28 */ &[],
        /* 29 */
        &[
            "?$Entryable@VWarningSequence@demo@sequence@@$00@demo@sequence@@",
            "ResultSequence@result@sequence@@",
            "WarningSequence@demo@sequence@@",
        ],
        /* 30 */
        &[
            "LoadingSequence@?A@sequence@@",
            "WaitSequence@?A@sequence@@",
        ],
        /* 31 */ &["TotalResultSequence@result@sequence@@"],
        /* 32 */ &[],
        /* 33 */
        &[
            "?$Entryable@VWarningSequence@demo@sequence@@$00@demo@sequence@@",
            "EAmExitRootSequence@entry@sequence@@",
            "WarningSequence@demo@sequence@@",
        ],
        /* 34 */
        &[
            "?$Entryable@VWarningSequence@demo@sequence@@$00@demo@sequence@@",
            "GameOverSequence@sequence@@",
            "WarningSequence@demo@sequence@@",
        ],
        /* 35 */ &["LoadingSequence@?A@sequence@@"],
        /* 36 */
        &[
            "?$Entryable@VAdvertiseSequence@demo@sequence@@$00@demo@sequence@@",
            "AdvertiseSequence@demo@sequence@@",
        ],
        /* 37 */
        &[
            "LoadingSequence@?A@sequence@@",
            "WaitSequence@?A@sequence@@",
        ],
        /* 38 */ &[],
        /* 39 */
        &[
            "?$Entryable@VWarningSequence@demo@sequence@@$00@demo@sequence@@",
            "BreakTimeSequence@dance@sequence@@",
            "WarningSequence@demo@sequence@@",
        ],
        /* 40 */ &["LoadingSequence@?A@sequence@@"],
        /* 41 */
        &[
            "?$Entryable@VWarningSequence@demo@sequence@@$00@demo@sequence@@",
            "PreEntrySequence@entry@sequence@@",
            "WarningSequence@demo@sequence@@",
        ],
        /* 42 */ &[],
        /* 43 */ &["TalentMeasurementSequence@dance@sequence@@"],
        /* 44 */ &["MatchingCautionSequence@entry@sequence@@"],
        /* 45 */ &[],
        /* 46 */ &["SelectMusicSequence@selectmusic@sequence@@"],
        /* 47 */ &["SelectMusicSequence@selectmusic@sequence@@"],
        /* 48 */ &["LoadingSequence@?A@sequence@@"],
        /* 49 */ &["MatchingDancePlaySequence@dance@sequence@@"],
        /* 50 */
        &[
            "?$Entryable@VWarningSequence@demo@sequence@@$00@demo@sequence@@",
            "LoadingSequence@?A@sequence@@",
            "WarningSequence@demo@sequence@@",
        ],
        /* 51 */ &["ResultSequence@result@sequence@@"],
        /* 52 */
        &[
            "LoadingSequence@?A@sequence@@",
            "WaitSequence@?A@sequence@@",
        ],
        /* 53 */ &["TotalResultSequence@result@sequence@@"],
        /* 54 */ &["LoadingSequence@?A@sequence@@"],
        /* 55 */ &["MatchingCautionSequence@entry@sequence@@"],
    ];

    static BUILD_20250805: [&[&str]; 58] = [
        /*  0 */ &["ResetSequence@?A@sequence@@"],
        /*  1 */
        &[
            "?$Entryable@VWarningSequence@demo@sequence@@$00@demo@sequence@@",
            "LoadingSequence@?A@sequence@@",
            "WaitSequence@?A@sequence@@",
            "WarningSequence@demo@sequence@@",
        ],
        /*  2 */ &["LoadingSequence@?A@sequence@@"],
        /*  3 */
        &[
            "LoadingSequence@?A@sequence@@",
            "WaitSequence@?A@sequence@@",
        ],
        /*  4 */ &[],
        /*  5 */ &["LoadCommonEventSequence@network@sequence@@"],
        /*  6 */ &["LoadingSequence@?A@sequence@@"],
        /*  7 */
        &[
            "?$Entryable@VWarningSequence@demo@sequence@@$00@demo@sequence@@",
            "WarningSequence@demo@sequence@@",
        ],
        /*  8 */ &["SimpleLogoSequence@demo@sequence@@"],
        /*  9 */
        &[
            "BemaniLogoSequence@demo@sequence@@",
            "SimpleLogoSequence@demo@sequence@@",
        ],
        /* 10 */ &["SimpleLogoSequence@demo@sequence@@"],
        /* 11 */
        &[
            "RsaLogoSequence@demo@sequence@@",
            "SimpleLogoSequence@demo@sequence@@",
        ],
        /* 12 */
        &[
            "?$Entryable@VLicenseSequence@demo@sequence@@$00@demo@sequence@@",
            "LicenseSequence@demo@sequence@@",
        ],
        /* 13 */
        &[
            "AnniversaryLogoSequence@demo@sequence@@",
            "SimpleLogoSequence@demo@sequence@@",
        ],
        /* 14 */
        &[
            "?$Entryable@VTitleSequence@demo@sequence@@$0A@@demo@sequence@@",
            "TitleSequence@demo@sequence@@",
        ],
        /* 15 */ &["HowToPlaySequence@demo@sequence@@"],
        /* 16 */
        &[
            "?$Entryable@VDemoPlaySequence@demo@sequence@@$00@demo@sequence@@",
            "DemoPlaySequence@demo@sequence@@",
        ],
        /* 17 */ &[],
        /* 18 */ &["LoadingSequence@?A@sequence@@"],
        /* 19 */
        &[
            "?$Entryable@VWarningSequence@demo@sequence@@$00@demo@sequence@@",
            "EAmEntryRootSequence@entry@sequence@@",
            "WarningSequence@demo@sequence@@",
        ],
        /* 20 */
        &[
            "?$Entryable@VWarningSequence@demo@sequence@@$00@demo@sequence@@",
            "SelectStyleSequence@entry@sequence@@",
            "WarningSequence@demo@sequence@@",
        ],
        /* 21 */ &["CautionSequence@entry@sequence@@"],
        /* 22 */ &["LoadingSequence@?A@sequence@@"],
        /* 23 */ &["HowToPlaySequence@demo@sequence@@"],
        /* 24 */ &["LoadingSequence@?A@sequence@@"],
        /* 25 */ &["SelectMusicSequence@selectmusic@sequence@@"],
        /* 26 */ &["SelectMusicTerminateSequence@selectmusic@sequence@@"],
        /* 27 */ &["LoadingSequence@?A@sequence@@"],
        /* 28 */ &["DancePlaySequence@dance@sequence@@"],
        /* 29 */ &["LoadingSequence@?A@sequence@@"],
        /* 30 */
        &[
            "?$Entryable@VWarningSequence@demo@sequence@@$00@demo@sequence@@",
            "ResultSequence@result@sequence@@",
            "WarningSequence@demo@sequence@@",
        ],
        /* 31 */
        &[
            "LoadingSequence@?A@sequence@@",
            "WaitSequence@?A@sequence@@",
        ],
        /* 32 */ &["TotalResultSequence@result@sequence@@"],
        /* 33 */ &["LoadingSequence@?A@sequence@@"],
        /* 34 */
        &[
            "?$Entryable@VWarningSequence@demo@sequence@@$00@demo@sequence@@",
            "EAmExitRootSequence@entry@sequence@@",
            "WarningSequence@demo@sequence@@",
        ],
        /* 35 */
        &[
            "?$Entryable@VWarningSequence@demo@sequence@@$00@demo@sequence@@",
            "GameOverSequence@sequence@@",
            "WarningSequence@demo@sequence@@",
        ],
        /* 36 */ &["LoadingSequence@?A@sequence@@"],
        /* 37 */
        &[
            "?$Entryable@VAdvertiseSequence@demo@sequence@@$00@demo@sequence@@",
            "AdvertiseSequence@demo@sequence@@",
        ],
        /* 38 */
        &[
            "LoadingSequence@?A@sequence@@",
            "WaitSequence@?A@sequence@@",
        ],
        /* 39 */
        &[
            "?$Entryable@VWarningSequence@demo@sequence@@$00@demo@sequence@@",
            "BreakTimeSequence@dance@sequence@@",
            "WarningSequence@demo@sequence@@",
        ],
        /* 40 */ &["LoadingSequence@?A@sequence@@"],
        /* 41 */
        &[
            "?$Entryable@VWarningSequence@demo@sequence@@$00@demo@sequence@@",
            "PreEntrySequence@entry@sequence@@",
            "WarningSequence@demo@sequence@@",
        ],
        /* 42 */ &["LoadingSequence@?A@sequence@@"],
        /* 43 */ &["TalentMeasurementSequence@dance@sequence@@"],
        /* 44 */ &["MatchingCautionSequence@entry@sequence@@"],
        /* 45 */ &["LoadingSequence@?A@sequence@@"],
        /* 46 */ &["SelectMusicSequence@selectmusic@sequence@@"],
        /* 47 */ &["SelectMusicTerminateSequence@selectmusic@sequence@@"],
        /* 48 */ &["SelectMusicSequence@selectmusic@sequence@@"],
        /* 49 */ &["SelectMusicTerminateSequence@selectmusic@sequence@@"],
        /* 50 */ &["LoadingSequence@?A@sequence@@"],
        /* 51 */ &["MatchingDancePlaySequence@dance@sequence@@"],
        /* 52 */
        &[
            "?$Entryable@VWarningSequence@demo@sequence@@$00@demo@sequence@@",
            "WarningSequence@demo@sequence@@",
        ],
        /* 53 */ &["ResultSequence@result@sequence@@"],
        /* 54 */
        &[
            "LoadingSequence@?A@sequence@@",
            "WaitSequence@?A@sequence@@",
        ],
        /* 55 */ &["TotalResultSequence@result@sequence@@"],
        /* 56 */ &["LoadingSequence@?A@sequence@@"],
        /* 57 */ &["MatchingCautionSequence@entry@sequence@@"],
    ];
}
