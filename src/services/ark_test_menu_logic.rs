//! Byte-shape decoders for `services::ark_test_menu`'s ark anchors (design
//! R85, research `G_operator_menu_rows.md` §3–4) — kept in step with
//! `scripts/sig_harness/ark_check.py`, which runs the same decoders over
//! every ark build offline.
//!
//! - **The instance global** (`ArkTestModeInstance::virtual_4`):
//!   `LEA R11,[RBX+cb]; MOV [rip+d32],R11` stores `&instance->createFont`
//!   (the draw-callback block, `cb` = 0x30 on every build) — instance =
//!   `*global − cb`. Never cleared after the menu exits: the caller checks
//!   the ark mode, readability and the RTTI vtable.
//! - **The current-node field**: the update's cursor dispatch
//!   (`MOV RAX,[testModeState]; XOR EDI,EDI; TEST RAX,RAX; JZ; MOV EDI,
//!   [RAX+mode]; TEST EDI,EDI; JZ …`) hands `MOV RDX,[RBX+node]` to the
//!   cursor movers; cross-checked against `virtual_4`'s three node stores
//!   (`MOV [RBX+main],RAX ×3; MOV RCX,RBX; CALL`), whose middle one is the
//!   current node (0x1e8; 0x1c8 on 20250805).
//! - **The property-tree exports** the ark calls (it imports them by
//!   ordinal): `property_search` / `node_name` / `node_type` / `node_read` /
//!   `node_write`, named per libavs family by a shared suffix scheme.
//! - **The Instance-menu write guard** ([`instance_write_safe`], design R90):
//!   `ArkTestModeInstance::activateItem` steps the cursor by the frame's
//!   press delta and repeats while the item is missing / disabled — with no
//!   press on such a row it never returns (the game hangs). Disabled is
//!   `event_mode` without free play ∧ idle, `game_mode` without idle,
//!   `selected/node == ecomodeOptions` outside region J and the
//!   `<EX SCORE>` label; `updateItemColors` draws exactly that grey and the
//!   rest white (the cursor row red). A write onto an item is safe when its
//!   label is still the one asked for, its action is static (never the two
//!   flag-dependent ones) and the latest capture drew it white with that
//!   label at its position (that settles the region / label tests).
//!
//! Pure (no `crate::` imports); mounted by `scripts/validate_touch_controls.sh`.

/// `LEA R11,[RBX+0x30]; MOV [rip+d32],R11`.
pub const INSTANCE_STORE: &str = "4C 8D 5B 30 4C 89 1D ?? ?? ?? ??";
/// The update's cursor dispatch head (the page-mode gate).
pub const CURSOR_DISPATCH: &str =
    "48 8B 05 ?? ?? ?? ?? 33 FF 48 85 C0 74 ?? 8B B8 ?? ?? 00 00 85 FF 74";
/// `virtual_4`'s node stores.
pub const NODE_STORES: &str =
    "48 89 83 ?? ?? 00 00 48 89 83 ?? ?? 00 00 48 89 83 ?? ?? 00 00 48 8B CB E8";
/// How far past the dispatch head the `MOV RDX,[RBX+node]` may lie.
const NODE_READ_WINDOW: usize = 0x40;

/// The libavs families whose property exports share the suffix scheme,
/// with the export that tells a family apart from a same-prefix one of
/// another scheme (`avs_resolver`'s 2.16.[3-7] check).
pub const PROPERTY_FAMILIES: [(&str, Option<&str>); 2] =
    [("XCnbrep7", Some("XCnbrep700013c")), ("XCgsqzn0", None)];
/// `property_search`, `property_node_name`, `property_node_type`,
/// `property_node_read`, `property_node_write` (s32 write = `(node, 6,
/// value)`).
pub const PROPERTY_SUFFIXES: [&str; 5] = ["0000a1", "0000a7", "0000a8", "0000ab", "0000ac"];

/// The five property export names of family `prefix`.
pub fn property_export_names(prefix: &str) -> [String; 5] {
    PROPERTY_SUFFIXES.map(|s| format!("{prefix}{s}"))
}

/// The ark anchors as derived from one image (offsets are image RVAs).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Anchors {
    /// The global holding `&instance->callbacks`.
    pub instance_global: usize,
    /// The callbacks block's offset in the instance.
    pub callbacks_off: usize,
    /// The current node's field in the instance.
    pub node_off: usize,
}

/// `"48 8B ?? …"` → bytes (`None` = wildcard); `None` on a bad token.
pub fn parse_pattern(s: &str) -> Option<Vec<Option<u8>>> {
    s.split_whitespace()
        .map(|t| match t {
            "??" => Some(None),
            _ => u8::from_str_radix(t, 16).ok().map(Some),
        })
        .collect()
}

/// Every offset where `pat` matches `hay`.
pub fn find_all(hay: &[u8], pat: &[Option<u8>]) -> Vec<usize> {
    let Some(&first) = pat.first() else {
        return Vec::new();
    };
    if hay.len() < pat.len() {
        return Vec::new();
    }
    (0..=hay.len() - pat.len())
        .filter(|&i| {
            first.is_none_or(|b| hay.get(i) == Some(&b))
                && pat
                    .iter()
                    .zip(&hay[i..])
                    .all(|(p, h)| p.is_none_or(|b| b == *h))
        })
        .collect()
}

fn the_one(image: &[u8], pattern: &str) -> Result<usize, &'static str> {
    let pat = parse_pattern(pattern).ok_or("bad pattern")?;
    match find_all(image, &pat).as_slice() {
        [one] => Ok(*one),
        [] => Err("not found"),
        _ => Err("not unique"),
    }
}

fn u32_at(image: &[u8], at: usize) -> Option<u32> {
    let b = image.get(at..at.checked_add(4)?)?;
    Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

/// Derive the anchors from a mapped ark image (RVAs = offsets into it).
pub fn derive(image: &[u8]) -> Result<Anchors, &'static str> {
    let store = the_one(image, INSTANCE_STORE).map_err(|_| "instance store")?;
    let callbacks_off = *image.get(store + 3).ok_or("instance store")? as usize;
    let disp = u32_at(image, store + 7).ok_or("instance store")? as i32;
    let global = (store as i64 + 11 + disp as i64) as usize;
    if global >= image.len() {
        return Err("instance global outside the image");
    }
    let head = the_one(image, CURSOR_DISPATCH).map_err(|_| "cursor dispatch")?;
    let from = head + CURSOR_DISPATCH.split_whitespace().count();
    let window = image
        .get(from..(from + NODE_READ_WINDOW).min(image.len()))
        .ok_or("cursor dispatch")?;
    let read = find_all(window, &[Some(0x48), Some(0x8B), Some(0x93)])
        .first()
        .copied()
        .ok_or("node read")?;
    let node_off = u32_at(window, read + 3).ok_or("node read")? as usize;
    let stores = the_one(image, NODE_STORES).map_err(|_| "node stores")?;
    if u32_at(image, stores + 10) != Some(node_off as u32) {
        return Err("node field disagrees with the node stores");
    }
    if !(0x100..0x400).contains(&node_off) || callbacks_off >= node_off {
        return Err("implausible field offsets");
    }
    Ok(Anchors {
        instance_global: global,
        callbacks_off,
        node_off,
    })
}

/// The actions whose enabled state follows run-time flags.
pub const DYNAMIC_ACTIONS: [&str; 2] = ["event_mode", "game_mode"];
/// The label `testModeItemEnabled` always refuses.
pub const NEVER_ENABLED_LABEL: &str = "<EX SCORE>";
/// Position tolerance of a draw ↔ item join (screen percent).
const POS_TOL: f32 = 0.05;

/// One Instance-menu item as read from the tree right before a write.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GuardItem<'a> {
    pub label: &'a str,
    pub action: &'a str,
    pub x: f32,
    pub y: f32,
    pub centred: bool,
}

/// One captured text: top-left / size in screen percent, `a r g b`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GuardDraw<'a> {
    pub text: &'a str,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub argb: [u8; 4],
}

/// The ark's `colorLabel` (alpha ignored): an enabled, unfocused row.
pub fn is_label_white(argb: [u8; 4]) -> bool {
    argb[1] == 0xff && argb[2] == 0xff && argb[3] == 0xff
}

fn draw_at(it: &GuardItem, d: &GuardDraw) -> bool {
    let (x, y) = if it.centred {
        (d.x + d.w / 2.0, d.y + d.h / 2.0)
    } else {
        (d.x, d.y)
    };
    (x - it.x).abs() <= POS_TOL && (y - it.y).abs() <= POS_TOL
}

/// Whether `list/itemCursor` may be written onto `item` of an Instance menu
/// (module doc): `expected` is the label the tap saw.
pub fn instance_write_safe(expected: &str, item: &GuardItem, draws: &[GuardDraw]) -> bool {
    if item.label != expected
        || item.label.trim() == NEVER_ENABLED_LABEL
        || item.action.is_empty()
        || DYNAMIC_ACTIONS.contains(&item.action)
    {
        return false;
    }
    let mut at = draws.iter().filter(|d| draw_at(item, d)).peekable();
    if at.peek().is_none() {
        return false;
    }
    let mut own = false;
    for d in at {
        if !is_label_white(d.argb) {
            return false;
        }
        own |= d.text == item.label;
    }
    own
}

#[cfg(test)]
mod tests {
    use super::*;

    const WHITE: [u8; 4] = [0xff, 0xff, 0xff, 0xff];
    const GREY: [u8; 4] = [0xff, 0x80, 0x80, 0x80];
    const RED: [u8; 4] = [0xff, 0xff, 0x00, 0x00];

    fn gi<'a>(label: &'a str, action: &'a str) -> GuardItem<'a> {
        GuardItem {
            label,
            action,
            x: 42.0,
            y: 24.0,
            centred: false,
        }
    }

    fn gd(text: &str, argb: [u8; 4]) -> GuardDraw<'_> {
        GuardDraw {
            text,
            x: 42.0,
            y: 24.0,
            w: 7.2,
            h: 2.0,
            argb,
        }
    }

    #[test]
    fn the_write_guard_needs_a_white_static_item_with_its_label() {
        let it = gi("GAME OPTIONS", "enter");
        assert!(instance_write_safe(
            "GAME OPTIONS",
            &it,
            &[gd("GAME OPTIONS", WHITE)]
        ));
        // Relabelled since the tap, grey / red / no draw / another text.
        assert!(!instance_write_safe(
            "> CLOCK <",
            &it,
            &[gd("GAME OPTIONS", WHITE)]
        ));
        assert!(!instance_write_safe(
            "GAME OPTIONS",
            &it,
            &[gd("GAME OPTIONS", GREY)]
        ));
        assert!(!instance_write_safe(
            "GAME OPTIONS",
            &it,
            &[gd("GAME OPTIONS", RED)]
        ));
        assert!(!instance_write_safe("GAME OPTIONS", &it, &[]));
        assert!(!instance_write_safe(
            "GAME OPTIONS",
            &it,
            &[gd("EXIT", WHITE)]
        ));
        // A grey draw at the same place spoils it.
        assert!(!instance_write_safe(
            "GAME OPTIONS",
            &it,
            &[gd("GAME OPTIONS", WHITE), gd("GAME OPTIONS", GREY)]
        ));
        // Elsewhere on screen does not count.
        let mut far = gd("GAME OPTIONS", WHITE);
        far.y = 26.0;
        assert!(!instance_write_safe("GAME OPTIONS", &it, &[far]));
        // Flag-dependent / never-enabled / action-less items: never.
        for (label, action) in [
            ("GAME MODE", "game_mode"),
            ("EVENT MODE", "event_mode"),
            ("<EX SCORE>", "ex_score"),
            ("GAME OPTIONS", ""),
        ] {
            let it = gi(label, action);
            assert!(
                !instance_write_safe(label, &it, &[gd(label, WHITE)]),
                "{label}"
            );
        }
        // A centred item joins at its centre.
        let mut c = gi("EXIT", "exit");
        c.centred = true;
        let mut d = gd("EXIT", WHITE);
        d.x = 42.0 - 1.2;
        d.w = 2.4;
        d.y = 23.0;
        assert!(instance_write_safe("EXIT", &c, &[d]));
        assert!(is_label_white([0x40, 0xff, 0xff, 0xff]));
        assert!(!is_label_white([0xff, 0xc0, 0xc0, 0xc0]));
    }

    fn hex(s: &str) -> Vec<u8> {
        (0..s.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&s[i..i + 2], 16).expect("hex"))
            .collect()
    }

    // arkmdxbio2 20260915 / 20250805 bytes at A1 / A2 / A4 (verbatim).
    const A1_0915: &str = "4c8d5b304c891dc94dc300";
    const A2_0915: &str = "488b05c053c30033ff4885c0742f8bb83001000085ff742583ff17742f83ff1b742a83ff1d7e0583ff1f7e20488b93e8010000488bcbe8accdffffeb0f488b93e8010000488bcbe8";
    const A4_0915: &str = "488983f0010000488983e8010000488983f8010000488bcbe810";
    const A1_0805: &str = "4c8d5b304c891d39fec100";
    const A2_0805: &str = "488b053004c20033ff4885c0742f8bb81001000085ff742583ff16742f83ff1a742a83ff1c7e0583ff1e7e20488b93c8010000488bcbe87ccdffffeb0f488b93c8010000488bcbe8";
    const A4_0805: &str = "488983d0010000488983c8010000488983d8010000488bcbe8e0";

    /// An image of `len` bytes with the three shapes at their real RVAs.
    fn image(len: usize, parts: &[(usize, &str)]) -> Vec<u8> {
        let mut v = vec![0xCCu8; len];
        for (at, h) in parts {
            let b = hex(h);
            v[*at..*at + b.len()].copy_from_slice(&b);
        }
        v
    }

    #[test]
    fn patterns_parse_and_match() {
        assert_eq!(
            parse_pattern("4C ?? 1d"),
            Some(vec![Some(0x4c), None, Some(0x1d)])
        );
        assert_eq!(parse_pattern("4C XY"), None);
        let hay = [1u8, 2, 3, 1, 9, 3];
        assert_eq!(find_all(&hay, &[Some(1), None, Some(3)]), vec![0, 3]);
        assert!(find_all(&hay, &[]).is_empty());
        assert!(find_all(&[1u8], &[Some(1), Some(2)]).is_empty());
    }

    #[test]
    fn the_20260915_anchors_derive() {
        let img = image(
            0xc50000,
            &[(0x12af4, A1_0915), (0x124f9, A2_0915), (0x12be3, A4_0915)],
        );
        assert_eq!(
            derive(&img),
            Ok(Anchors {
                instance_global: 0xc478c8,
                callbacks_off: 0x30,
                node_off: 0x1e8,
            })
        );
    }

    #[test]
    fn the_20250805_anchors_derive() {
        let img = image(
            0xc40000,
            &[(0x12c44, A1_0805), (0x12649, A2_0805), (0x12d33, A4_0805)],
        );
        assert_eq!(
            derive(&img),
            Ok(Anchors {
                instance_global: 0xc32a88,
                callbacks_off: 0x30,
                node_off: 0x1c8,
            })
        );
    }

    #[test]
    fn a_missing_duplicate_or_disagreeing_shape_fails() {
        let parts = [(0x12af4, A1_0915), (0x124f9, A2_0915), (0x12be3, A4_0915)];
        assert_eq!(derive(&image(0xc50000, &parts[1..])), Err("instance store"));
        let mut dup = parts.to_vec();
        dup.push((0x20000, A1_0915));
        assert_eq!(derive(&image(0xc50000, &dup)), Err("instance store"));
        // The node stores of the other build: the cross-check fails.
        let mixed = [(0x12af4, A1_0915), (0x124f9, A2_0915), (0x12be3, A4_0805)];
        assert_eq!(
            derive(&image(0xc50000, &mixed)),
            Err("node field disagrees with the node stores")
        );
        // The global outside the image.
        assert_eq!(
            derive(&image(0x20000, &[(0x12af4, A1_0915)])),
            Err("instance global outside the image")
        );
    }

    #[test]
    fn property_exports_are_named_per_family() {
        assert_eq!(
            property_export_names("XCnbrep7"),
            [
                "XCnbrep70000a1",
                "XCnbrep70000a7",
                "XCnbrep70000a8",
                "XCnbrep70000ab",
                "XCnbrep70000ac"
            ]
        );
        assert_eq!(property_export_names("XCgsqzn0")[4], "XCgsqzn00000ac");
    }
}
