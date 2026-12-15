//! The libafp inspector's pure half (design R59, §4.7): the AOBs that
//! locate libafp's internal point hit-test, their derivation over an
//! image-layout byte slice, the layer order the inspector walks and the
//! per-tap report lines.
//!
//! **What is derived** (original libafp 2.13.7t1 only — the replacement
//! runtime has none of it, and every miss fails closed):
//!
//! * the **walker** ([`WALKER`], unique): "topmost display object under the
//!   current layer's mouse". Its `MOV RAX,[rip+disp32]` at +7 names the
//!   **current-layer global** (the layer object every libafp export sets
//!   and restores around its work) and its `E8` at +0x82 calls the
//!   recursive **hit-test** `(node, x, y, exclude, flags, out) -> node`
//!   with `flags = 1` (skip `_visible = false` clips) and `out = NULL` —
//!   the call protocol the inspector replays. The walker's loop (root at
//!   layer +0x1A0, last sibling via +0x68, then +0x60 downwards) is part of
//!   the pattern, so it also pins those offsets.
//! * the **layer id tables**, from the exported `afp_layer_set_mouse_status`
//!   ([`MOUSE_STATUS_SHAPE`], matched at the export itself): an
//!   image-base-relative table of two layer-object arrays (id type 1 / 2)
//!   and their `i16` counts, validated exactly as the export does
//!   (`state +4 > 0`, `id +0x1C`). The walker sits a fixed short distance
//!   before the export ([`MAX_WALKER_TO_EXPORT`]).
//! * the **layer display filter** ([`DISPLAY_FILTER`], unique, inside
//!   `afp_do_display`): a layer is drawn when `state > 0`, `flags +8 & 0x10`
//!   is clear and `attribute +0 & 1` (visible) is set; layers are drawn by
//!   ascending `priority +0xC` (group `+0xE`).
//! * the **object path builder** ([`NODE_PATH`], unique, recursive):
//!   `flags +0x30` (bit 4 = removed, 0x4000000 = named), `+0x34 & 0x4000`
//!   (no path), depth `+0x8A` (0 = root), parent `+0x50`, name
//!   `char*` / unnamed instance number at `+0x70`.
//!
//! Every offset constant below is one of those embedded in a pattern, so a
//! full match pins the layout the inspector reads.
//!
//! Pure (no `crate::` imports); mounted by `scripts/validate_touch_controls.sh`
//! (unit tests) and `scripts/sig_harness/afp_inspector_check.sh` (the real
//! DLLs, mapped like the loader).

/// The walker (`48 83 EC 58 …` through the hit-test call and the sibling
/// step).
pub const WALKER: &str = "48 83 EC 58 49 89 C9 48 8B 05 ?? ?? ?? ?? 48 85 C0 0F 84 ?? ?? ?? ?? \
     48 8B 90 A0 01 00 00 48 85 D2 44 0F BF 40 4A 0F BF 48 4C 74 ?? 48 8B 42 68 48 85 C0 74 ?? \
     48 89 C2 48 8B 40 68 48 85 C0 75 ?? 48 85 D2 74 ?? 48 89 5C 24 48 48 89 D3 48 89 74 24 40 \
     4C 89 CE 48 89 7C 24 38 89 CF 4C 89 64 24 30 45 89 C4 48 89 D9 44 89 E2 41 89 F8 49 89 F1 \
     C7 44 24 20 01 00 00 00 48 C7 44 24 28 00 00 00 00 E8 ?? ?? ?? ?? 48 85 C0 75 ?? \
     48 8B 5B 60 48 85 DB 75 ??";
/// Offset of the current-layer global's disp32 in [`WALKER`].
pub const WALKER_CURRENT_DISP: usize = 10;
/// Offset of the hit-test `E8` in [`WALKER`].
pub const WALKER_HIT_CALL: usize = 0x82;

/// The head of `afp_layer_set_mouse_status`, matched AT the export.
pub const MOUSE_STATUS_SHAPE: &str = "41 56 48 83 EC 20 89 C8 4C 8D 1D ?? ?? ?? ?? \
     3D 00 00 00 78 74 ?? 41 89 C2 41 C1 EA 1B 41 83 E2 0F 41 FF CA 41 83 FA 02 73 ?? \
     0F B7 C8 47 0F BF B4 53 ?? ?? ?? ?? 41 3B CE 7D ?? 4F 8B 94 D3 ?? ?? ?? ?? \
     4D 8B 14 CA 4D 85 D2 74 ?? 41 83 7A 04 00 7E ?? 41 3B 42 1C 74 ??";
/// `LEA R11,[rip+disp32]` (must name the image base) — the disp32 offset.
pub const MOUSE_STATUS_BASE_DISP: usize = 11;
/// Image-base-relative `i16` counts (`MOVSX R14D,word [R11+R10*2+disp32]`).
pub const MOUSE_STATUS_COUNTS_DISP: usize = 50;
/// Image-base-relative table pointers (`MOV R10,[R11+R10*8+disp32]`).
pub const MOUSE_STATUS_TABLES_DISP: usize = 63;
/// The walker precedes the export by at most this much (0xD0 on 2.13.7t1).
pub const MAX_WALKER_TO_EXPORT: usize = 0x100;

/// `afp_do_display`'s per-layer filter (the group pass, id type 1).
pub const DISPLAY_FILTER: &str = "4C 8B 1C C8 4D 85 DB 74 ?? 41 BA 01 00 00 00 41 83 7B 04 00 \
     44 0F 4E D2 EB ?? 41 89 D2 45 85 D2 74 ?? 41 F6 43 08 10 75 ?? 45 0F B7 53 0E 45 3B D4 \
     75 ?? 41 F6 03 01 74 ?? 48 63 ED 45 0F B7 5B 0C";

/// libafp's recursive object path builder (`…_make_object_path_name_sub`).
pub const NODE_PATH: &str = "53 56 41 54 41 55 41 56 55 48 83 EC 38 49 89 D5 8B 05 ?? ?? ?? ?? \
     44 89 CE 89 44 24 30 45 89 C6 49 89 CC 4D 85 ED 0F 84 ?? ?? ?? ?? 41 83 FE 04 \
     0F 8C ?? ?? ?? ?? 4D 85 E4 0F 84 ?? ?? ?? ?? 41 8B 54 24 30 F6 C2 04 0F 85 ?? ?? ?? ?? \
     41 F7 44 24 34 00 40 00 00 0F 85 ?? ?? ?? ?? 41 0F BF 84 24 8A 00 00 00 85 C0 \
     0F 8C ?? ?? ?? ?? 0F 84 ?? ?? ?? ?? 4C 89 EA 45 89 F0 41 89 F1 49 8B 4C 24 50 \
     E8 ?? ?? ?? ?? 4C 89 E9 E8 ?? ?? ?? ?? 89 C5 49 8B 5C 24 70 48 85 DB 75 ?? \
     48 8D 5C 24 30 E9 ?? ?? ?? ?? 33 C9 41 F7 44 24 30 00 00 00 04 0F 85 ?? ?? ?? ?? \
     45 8B 4C 24 70";
/// Offset of the builder's recursive `E8` (it must call itself).
pub const NODE_PATH_SELF_CALL: usize = 129;

// Layer object (pinned by WALKER / MOUSE_STATUS_SHAPE / DISPLAY_FILTER).
pub const LAYER_ATTRIBUTE: usize = 0x00;
pub const LAYER_ATTRIBUTE_VISIBLE: u8 = 0x01;
pub const LAYER_STATE: usize = 0x04;
pub const LAYER_FLAGS: usize = 0x08;
pub const LAYER_FLAGS_NOT_DRAWN: u8 = 0x10;
pub const LAYER_PRIORITY: usize = 0x0C;
pub const LAYER_GROUP: usize = 0x0E;
pub const LAYER_ID: usize = 0x1C;
pub const LAYER_ROOT: usize = 0x1A0;
/// Bytes of a layer object the inspector reads.
pub const LAYER_SPAN: usize = LAYER_ROOT + 8;

// Display node (pinned by WALKER / NODE_PATH).
pub const NODE_FLAGS: usize = 0x30;
pub const NODE_FLAGS_REMOVED: u32 = 0x4;
pub const NODE_FLAGS_NAMED: u32 = 0x0400_0000;
pub const NODE_FLAGS2: usize = 0x34;
pub const NODE_FLAGS2_NO_PATH: u32 = 0x4000;
pub const NODE_PARENT: usize = 0x50;
pub const NODE_PREV: usize = 0x60;
pub const NODE_NEXT: usize = 0x68;
pub const NODE_NAME: usize = 0x70;
pub const NODE_DEPTH: usize = 0x8A;
/// Bytes of a node the inspector reads.
pub const NODE_SPAN: usize = NODE_DEPTH + 2;

/// Layer objects per id type the inspector reads at most.
pub const MAX_LAYERS_PER_TABLE: usize = 4096;
/// Drawn layers hit-tested per tap.
pub const MAX_LAYERS_TESTED: usize = 64;
/// Top-level siblings visited per layer.
pub const MAX_SIBLINGS: usize = 1024;
/// Hits reported per tap.
pub const MAX_HITS: usize = 4;
/// Path segments read per hit.
pub const MAX_PATH_DEPTH: usize = 48;
/// Name bytes read per segment.
pub const MAX_NAME: usize = 64;

/// A parsed AOB: `None` = wildcard.
pub type Pattern = Vec<Option<u8>>;

/// Parse `"48 8B ?? …"` (`?` or `??` = wildcard).
pub fn parse(pattern: &str) -> Option<Pattern> {
    pattern
        .split_whitespace()
        .map(|t| {
            if t.chars().all(|c| c == '?') {
                Some(None)
            } else {
                u8::from_str_radix(t, 16).ok().map(Some)
            }
        })
        .collect()
}

/// Whether `pat` matches `hay` at `at`.
pub fn matches_at(hay: &[u8], at: usize, pat: &[Option<u8>]) -> bool {
    let Some(window) = at.checked_add(pat.len()).and_then(|end| hay.get(at..end)) else {
        return false;
    };
    window
        .iter()
        .zip(pat)
        .all(|(b, p)| p.map_or(true, |v| v == *b))
}

/// Match offsets of `pat` in `hay`, at most `limit`.
pub fn find_all(hay: &[u8], pat: &[Option<u8>], limit: usize) -> Vec<usize> {
    let mut out = Vec::new();
    let Some(first) = pat.first().copied().flatten() else {
        return out;
    };
    if pat.len() > hay.len() {
        return out;
    }
    for at in 0..=hay.len() - pat.len() {
        if hay.get(at) == Some(&first) && matches_at(hay, at, pat) {
            out.push(at);
            if out.len() >= limit {
                break;
            }
        }
    }
    out
}

fn rd_i32(image: &[u8], at: usize) -> Option<i32> {
    let b = image.get(at..at.checked_add(4)?)?;
    Some(i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

/// Target RVA of a rel32 / RIP disp32 at `disp_at` whose instruction ends
/// at `end`.
fn rel_target(image: &[u8], disp_at: usize, end: usize) -> Option<usize> {
    let d = rd_i32(image, disp_at)? as i64;
    usize::try_from(end as i64 + d).ok()
}

/// The derived sites, as RVAs (image-base-relative).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sites {
    pub walker: usize,
    pub hit_test: usize,
    pub current_layer: usize,
    /// Two layer-object array pointers (id type 1, 2).
    pub layer_tables: usize,
    /// Two `i16` counts.
    pub layer_counts: usize,
    pub display_filter: usize,
    pub node_path: usize,
}

/// The first derivation step that failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Miss {
    /// The walker matched this many times (0 = not the original libafp).
    Walker(usize),
    /// The hit-test call or the current-layer global left the image.
    WalkerTargets,
    /// `afp_layer_set_mouse_status` is not exported.
    Export,
    /// The export does not have the expected shape.
    ExportShape,
    /// The export's base `LEA` does not name the image base, or its tables
    /// leave the image.
    ExportTables,
    /// The walker is not just before the export.
    WalkerDistance,
    DisplayFilter(usize),
    NodePath(usize),
    /// The path builder's recursive call does not call itself.
    NodePathSelfCall,
}

impl Miss {
    pub fn describe(&self) -> String {
        match self {
            Miss::Walker(n) => format!("walker AOB matched {} time(s)", n),
            Miss::WalkerTargets => "walker hit-test / current-layer targets out of image".into(),
            Miss::Export => "afp_layer_set_mouse_status not exported".into(),
            Miss::ExportShape => "afp_layer_set_mouse_status shape mismatch".into(),
            Miss::ExportTables => "layer id tables not image-base relative".into(),
            Miss::WalkerDistance => "walker not just before afp_layer_set_mouse_status".into(),
            Miss::DisplayFilter(n) => format!("display filter AOB matched {} time(s)", n),
            Miss::NodePath(n) => format!("object path AOB matched {} time(s)", n),
            Miss::NodePathSelfCall => "object path builder does not recurse".into(),
        }
    }
}

fn unique(image: &[u8], pattern: &str) -> Result<usize, usize> {
    let Some(pat) = parse(pattern) else {
        return Err(0);
    };
    let hits = find_all(image, &pat, 2);
    match hits.as_slice() {
        [one] => Ok(*one),
        _ => Err(hits.len()),
    }
}

/// Derive every site from `image` (byte `i` = RVA `i`) and the RVA of the
/// `afp_layer_set_mouse_status` export.
pub fn derive(image: &[u8], mouse_status_rva: Option<usize>) -> Result<Sites, Miss> {
    let walker = unique(image, WALKER).map_err(Miss::Walker)?;
    let current_layer = rel_target(
        image,
        walker + WALKER_CURRENT_DISP,
        walker + WALKER_CURRENT_DISP + 4,
    )
    .ok_or(Miss::WalkerTargets)?;
    let hit_test = rel_target(
        image,
        walker + WALKER_HIT_CALL + 1,
        walker + WALKER_HIT_CALL + 5,
    )
    .ok_or(Miss::WalkerTargets)?;
    if current_layer.saturating_add(8) > image.len()
        || hit_test >= image.len()
        || hit_test == walker
    {
        return Err(Miss::WalkerTargets);
    }

    let export = mouse_status_rva.ok_or(Miss::Export)?;
    let shape = parse(MOUSE_STATUS_SHAPE).ok_or(Miss::ExportShape)?;
    if !matches_at(image, export, &shape) {
        return Err(Miss::ExportShape);
    }
    let base = rel_target(
        image,
        export + MOUSE_STATUS_BASE_DISP,
        export + MOUSE_STATUS_BASE_DISP + 4,
    );
    let counts =
        rd_i32(image, export + MOUSE_STATUS_COUNTS_DISP).and_then(|d| usize::try_from(d).ok());
    let tables =
        rd_i32(image, export + MOUSE_STATUS_TABLES_DISP).and_then(|d| usize::try_from(d).ok());
    let (Some(0), Some(layer_counts), Some(layer_tables)) = (base, counts, tables) else {
        return Err(Miss::ExportTables);
    };
    if layer_tables.saturating_add(16) > image.len() || layer_counts.saturating_add(4) > image.len()
    {
        return Err(Miss::ExportTables);
    }
    if export <= walker || export - walker > MAX_WALKER_TO_EXPORT {
        return Err(Miss::WalkerDistance);
    }

    let display_filter = unique(image, DISPLAY_FILTER).map_err(Miss::DisplayFilter)?;
    let node_path = unique(image, NODE_PATH).map_err(Miss::NodePath)?;
    let call = node_path + NODE_PATH_SELF_CALL;
    if rel_target(image, call + 1, call + 5) != Some(node_path) {
        return Err(Miss::NodePathSelfCall);
    }
    Ok(Sites {
        walker,
        hit_test,
        current_layer,
        layer_tables,
        layer_counts,
        display_filter,
        node_path,
    })
}

/// A drawn layer, as the inspector found it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LayerRow {
    pub table: usize,
    pub index: usize,
    pub priority: u16,
    pub group: u16,
    pub id: u32,
}

/// Whether a layer object's fields say libafp draws it.
pub fn layer_drawn(state: i32, flags: u8, attribute: u8) -> bool {
    state > 0 && flags & LAYER_FLAGS_NOT_DRAWN == 0 && attribute & LAYER_ATTRIBUTE_VISIBLE != 0
}

/// Top-down: `afp_do_display` draws by ascending priority, id type 1
/// before type 2, ascending index — the last drawn is on top. (The game
/// also orders whole groups; across groups this is an approximation, which
/// is why the inspector reports every hit, not just the first.)
pub fn order_top_down(rows: &mut [LayerRow]) {
    rows.sort_by(|a, b| (b.priority, b.table, b.index).cmp(&(a.priority, a.table, a.index)));
}

/// One path segment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Segment {
    Named(String),
    /// Unnamed instance (libafp names it `instance<n>`).
    Instance(u32),
}

/// `/a/b/instance3` from segments listed root-first.
pub fn join_path(root_first: &[Segment]) -> String {
    let mut out = String::new();
    for s in root_first {
        out.push('/');
        match s {
            Segment::Named(n) => out.push_str(n),
            Segment::Instance(i) => out.push_str(&format!("instance{}", i)),
        }
    }
    if out.is_empty() {
        out.push('/');
    }
    out
}

/// The deepest `_usr` name on a root-first path.
pub fn deepest_usr(root_first: &[Segment]) -> Option<&str> {
    root_first.iter().rev().find_map(|s| match s {
        Segment::Named(n) if n.ends_with("_usr") => Some(n.as_str()),
        _ => None,
    })
}

/// A hit, ready to report.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HitRow {
    pub layer: LayerRow,
    pub layer_name: Option<String>,
    pub path: Vec<Segment>,
}

/// The log lines for one tap. `at = None` = redacted (R41): one line, no
/// coordinates, no hits.
pub fn tap_report(
    contact: u32,
    at: Option<(f32, f32)>,
    scene: i32,
    hits: &[HitRow],
    tested: usize,
    truncated: bool,
) -> Vec<String> {
    let Some((x, y)) = at else {
        return vec![format!("afp-inspector Tap c={} redacted", contact)];
    };
    let head = format!(
        "afp-inspector Tap c={} at ({:.0},{:.0}) scene {}",
        contact, x, y, scene
    );
    if hits.is_empty() {
        return vec![format!(
            "{} -> no clip ({} layer(s) tested{})",
            head,
            tested,
            if truncated { ", truncated" } else { "" }
        )];
    }
    hits.iter()
        .enumerate()
        .map(|(i, h)| {
            format!(
                "{} #{}/{} layer 0x{:X} \"{}\" prio {} group {} -> {} (usr {})",
                head,
                i + 1,
                hits.len(),
                h.layer.id,
                h.layer_name.as_deref().unwrap_or("?"),
                h.layer.priority,
                h.layer.group,
                join_path(&h.path),
                deepest_usr(&h.path).unwrap_or("none")
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A concrete instance of `pattern` (wildcards = 0xCC) written at `at`.
    fn place(image: &mut [u8], at: usize, pattern: &str) {
        for (i, b) in parse(pattern).expect("pattern").into_iter().enumerate() {
            image[at + i] = b.unwrap_or(0xCC);
        }
    }

    fn put_i32(image: &mut [u8], at: usize, v: i32) {
        image[at..at + 4].copy_from_slice(&v.to_le_bytes());
    }

    const WALKER_AT: usize = 0x1000;
    const EXPORT_AT: usize = WALKER_AT + 0xD0;
    const FILTER_AT: usize = 0x3000;
    const PATH_AT: usize = 0x4000;
    const HIT_AT: usize = 0x5000;
    const CUR_AT: usize = 0x8000;
    const TABLES_AT: usize = 0x8100;
    const COUNTS_AT: usize = 0x8110;

    fn image() -> Vec<u8> {
        let mut img = vec![0u8; 0x9000];
        place(&mut img, WALKER_AT, WALKER);
        put_i32(
            &mut img,
            WALKER_AT + WALKER_CURRENT_DISP,
            (CUR_AT as i64 - (WALKER_AT + WALKER_CURRENT_DISP + 4) as i64) as i32,
        );
        put_i32(
            &mut img,
            WALKER_AT + WALKER_HIT_CALL + 1,
            (HIT_AT as i64 - (WALKER_AT + WALKER_HIT_CALL + 5) as i64) as i32,
        );
        place(&mut img, EXPORT_AT, MOUSE_STATUS_SHAPE);
        put_i32(
            &mut img,
            EXPORT_AT + MOUSE_STATUS_BASE_DISP,
            -((EXPORT_AT + MOUSE_STATUS_BASE_DISP + 4) as i32),
        );
        put_i32(
            &mut img,
            EXPORT_AT + MOUSE_STATUS_COUNTS_DISP,
            COUNTS_AT as i32,
        );
        put_i32(
            &mut img,
            EXPORT_AT + MOUSE_STATUS_TABLES_DISP,
            TABLES_AT as i32,
        );
        place(&mut img, FILTER_AT, DISPLAY_FILTER);
        place(&mut img, PATH_AT, NODE_PATH);
        let call = PATH_AT + NODE_PATH_SELF_CALL;
        put_i32(
            &mut img,
            call + 1,
            (PATH_AT as i64 - (call + 5) as i64) as i32,
        );
        img
    }

    #[test]
    fn patterns_parse_and_pin_the_documented_offsets() {
        let walker = parse(WALKER).expect("walker");
        assert_eq!(walker[WALKER_HIT_CALL], Some(0xE8));
        assert_eq!(&walker[7..10], &[Some(0x48), Some(0x8B), Some(0x05)]);
        assert!(walker.len() > WALKER_HIT_CALL + 5);
        let shape = parse(MOUSE_STATUS_SHAPE).expect("shape");
        assert_eq!(&shape[8..11], &[Some(0x4C), Some(0x8D), Some(0x1D)]);
        assert_eq!(shape[MOUSE_STATUS_COUNTS_DISP - 1], Some(0x53));
        assert_eq!(shape[MOUSE_STATUS_TABLES_DISP - 1], Some(0xD3));
        let path = parse(NODE_PATH).expect("path");
        assert_eq!(path[NODE_PATH_SELF_CALL], Some(0xE8));
        assert!(parse(DISPLAY_FILTER).is_some());
        assert!(parse("48 ZZ").is_none());
    }

    #[test]
    fn derives_every_site() {
        let img = image();
        let s = derive(&img, Some(EXPORT_AT)).expect("derive");
        assert_eq!(s.walker, WALKER_AT);
        assert_eq!(s.current_layer, CUR_AT);
        assert_eq!(s.hit_test, HIT_AT);
        assert_eq!(s.layer_tables, TABLES_AT);
        assert_eq!(s.layer_counts, COUNTS_AT);
        assert_eq!(s.display_filter, FILTER_AT);
        assert_eq!(s.node_path, PATH_AT);
    }

    #[test]
    fn fails_closed() {
        // No walker (the replacement runtime).
        let mut img = image();
        img[WALKER_AT] = 0x90;
        assert_eq!(derive(&img, Some(EXPORT_AT)), Err(Miss::Walker(0)));
        // Two walkers.
        let mut img = image();
        place(&mut img, 0x6000, WALKER);
        assert_eq!(derive(&img, Some(EXPORT_AT)), Err(Miss::Walker(2)));
        // Hit-test call leaves the image.
        let mut img = image();
        put_i32(&mut img, WALKER_AT + WALKER_HIT_CALL + 1, 0x7000_0000);
        assert_eq!(derive(&img, Some(EXPORT_AT)), Err(Miss::WalkerTargets));
        // Export missing / wrong shape / LEA not the image base.
        let img = image();
        assert_eq!(derive(&img, None), Err(Miss::Export));
        assert_eq!(derive(&img, Some(EXPORT_AT + 1)), Err(Miss::ExportShape));
        let mut img = image();
        put_i32(&mut img, EXPORT_AT + MOUSE_STATUS_BASE_DISP, 0);
        assert_eq!(derive(&img, Some(EXPORT_AT)), Err(Miss::ExportTables));
        let mut img = image();
        put_i32(&mut img, EXPORT_AT + MOUSE_STATUS_TABLES_DISP, 0x10_0000);
        assert_eq!(derive(&img, Some(EXPORT_AT)), Err(Miss::ExportTables));
        // The walker far from the export.
        let mut img = image();
        let far = 0x2000;
        let shape: Vec<u8> = img[EXPORT_AT..EXPORT_AT + 0x60].to_vec();
        img[far..far + 0x60].copy_from_slice(&shape);
        put_i32(
            &mut img,
            far + MOUSE_STATUS_BASE_DISP,
            -((far + MOUSE_STATUS_BASE_DISP + 4) as i32),
        );
        assert_eq!(derive(&img, Some(far)), Err(Miss::WalkerDistance));
        // Layout pins.
        let mut img = image();
        img[FILTER_AT] = 0x90;
        assert_eq!(derive(&img, Some(EXPORT_AT)), Err(Miss::DisplayFilter(0)));
        let mut img = image();
        img[PATH_AT] = 0x90;
        assert_eq!(derive(&img, Some(EXPORT_AT)), Err(Miss::NodePath(0)));
        let mut img = image();
        put_i32(&mut img, PATH_AT + NODE_PATH_SELF_CALL + 1, 0);
        assert_eq!(derive(&img, Some(EXPORT_AT)), Err(Miss::NodePathSelfCall));
        // Every miss has a description.
        assert!(Miss::Walker(0).describe().contains("0 time"));
    }

    #[test]
    fn layer_filter_matches_the_display_pass() {
        assert!(layer_drawn(1, 0, 1));
        assert!(!layer_drawn(0, 0, 1));
        assert!(!layer_drawn(1, 0x10, 1));
        assert!(!layer_drawn(1, 0, 0));
        assert!(layer_drawn(3, 0x2F & !0x10, 0x81));
    }

    #[test]
    fn layers_are_ordered_top_down() {
        let row = |table, index, priority| LayerRow {
            table,
            index,
            priority,
            group: 0,
            id: 0,
        };
        let mut rows = vec![row(0, 0, 5), row(1, 0, 5), row(0, 3, 9), row(0, 2, 5)];
        order_top_down(&mut rows);
        assert_eq!(
            rows,
            vec![row(0, 3, 9), row(1, 0, 5), row(0, 2, 5), row(0, 0, 5)]
        );
    }

    #[test]
    fn paths_and_usr_names() {
        let p = vec![
            Segment::Named("_level0".into()),
            Segment::Named("choice_usr".into()),
            Segment::Named("item_03_usr".into()),
            Segment::Instance(12),
        ];
        assert_eq!(join_path(&p), "/_level0/choice_usr/item_03_usr/instance12");
        assert_eq!(deepest_usr(&p), Some("item_03_usr"));
        assert_eq!(join_path(&[]), "/");
        assert_eq!(deepest_usr(&[Segment::Instance(1)]), None);
    }

    #[test]
    fn report_lines() {
        let hit = HitRow {
            layer: LayerRow {
                table: 0,
                index: 4,
                priority: 30,
                group: 2,
                id: 0x0800_0004,
            },
            layer_name: Some("select_music".into()),
            path: vec![Segment::Named("tenkey3_usr".into())],
        };
        let lines = tap_report(7, Some((640.4, 360.6)), 25, &[hit.clone(), hit], 12, false);
        assert_eq!(lines.len(), 2);
        assert!(lines[0].contains("at (640,361) scene 25 #1/2 layer 0x8000004"));
        assert!(
            lines[0].contains("\"select_music\" prio 30 group 2 -> /tenkey3_usr (usr tenkey3_usr)")
        );
        let none = tap_report(7, Some((1.0, 2.0)), 25, &[], 12, true);
        assert_eq!(
            none,
            vec!["afp-inspector Tap c=7 at (1,2) scene 25 -> no clip (12 layer(s) tested, truncated)"]
        );
    }

    #[test]
    fn redacted_report_carries_nothing() {
        let hit = HitRow {
            layer: LayerRow {
                table: 0,
                index: 0,
                priority: 1,
                group: 1,
                id: 1,
            },
            layer_name: Some("entry".into()),
            path: vec![Segment::Named("pin_usr".into())],
        };
        let lines = tap_report(3, None, 19, &[hit], 5, false);
        assert_eq!(lines, vec!["afp-inspector Tap c=3 redacted"]);
    }

    #[test]
    fn scanner_edges() {
        let pat = parse("AA ?? CC").expect("pattern");
        assert_eq!(
            find_all(&[0xAA, 0x00, 0xCC, 0xAA, 0x01, 0xCC], &pat, 8),
            vec![0, 3]
        );
        assert_eq!(find_all(&[0xAA, 0x00], &pat, 8), Vec::<usize>::new());
        assert!(!matches_at(&[0xAA, 0x00, 0xCC], usize::MAX, &pat));
        assert_eq!(
            find_all(&[0xAA], &parse("?? AA").expect("p"), 8),
            Vec::<usize>::new()
        );
    }
}
