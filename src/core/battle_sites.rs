//! What online battle patches in `gamemdx`, as data plus a finder — one
//! definition shared by `services::battle_net` (which runs at `ea3_boot`,
//! before the signature store exists) and by
//! `SignatureStore::derive_battle_sites` (which publishes them, so
//! `scripts/validate_signatures.sh` proves them on every supported build).
//! Pure: `core::scanner`, PE headers and raw unaligned reads.
//!
//! - **The cabinet gate.** Battle is refused on every cabinet but the gold one in
//!   three functions, each comparing the cabinet classifier's result with the gold
//!   values 6–8: `ArkActor::onInitialize` (three calls; decides whether discovery
//!   is set up at all), `ArkActor::onUpdate` (three; writes the beacon) and
//!   `LibComm::Init` (two). Only these eight calls are redirected; the classifier
//!   has 20 other callers (lights, audio, timing presets, layouts) that must go on
//!   seeing the real cabinet.
//! - **`CNetworkManager::WaitLocalMatchingSearch`**, where the game chooses its
//!   side of the match.
//! - **The import slots** through which `gamemdx` calls sockets and find-circle.
//!   Only its battle code uses them: e-amusement's and find-circle's own traffic
//!   is made inside `libavs-win64-ea3.dll`.
//!
//! See `docs/in_shop_battle_system.md` §3.1, §5.5, §6.4.

use crate::core::scanner;

pub const AVS: &str = "libavs-win64.dll";
pub const EA3: &str = "libavs-win64-ea3.dll";

/// The functions replaced in ONLINE mode, by library and ordinal (`gamemdx`
/// imports both libraries by ordinal; the export names are obfuscated).
pub const IMPORTS: [(&str, u16, &str); 24] = [
    (AVS, 119, "avs_net_ctrl"),
    (AVS, 122, "avs_net_socket"),
    (AVS, 123, "avs_net_setsockopt"),
    (AVS, 125, "avs_net_bind"),
    (AVS, 126, "avs_net_connect"),
    (AVS, 127, "avs_net_listen"),
    (AVS, 128, "avs_net_accept"),
    (AVS, 129, "avs_net_close"),
    (AVS, 131, "avs_net_send"),
    (AVS, 132, "avs_net_sendto"),
    (AVS, 135, "avs_net_recv"),
    (AVS, 136, "avs_net_recvfrom"),
    (AVS, 139, "avs_net_poll"),
    (AVS, 144, "avs_net_get_peername"),
    (EA3, 98, "find_circle_create"),
    (EA3, 99, "find_circle_destroy"),
    (EA3, 100, "find_circle_regist_callback"),
    (EA3, 101, "find_circle_write_data"),
    (EA3, 102, "find_circle_node_open"),
    (EA3, 103, "find_circle_node_close"),
    (EA3, 104, "find_circle_node_next"),
    (EA3, 106, "find_circle_node_read_addr"),
    (EA3, 107, "find_circle_node_read_tag"),
    (EA3, 108, "find_circle_node_read_data"),
];

/// Calls of the classifier in `onInitialize`, `onUpdate` and `LibComm::Init`
/// (the last has one that decides and one that is only logged).
const GATE_CALLS: [usize; 3] = [3, 3, 2];

#[derive(Debug, Clone)]
pub struct Sites {
    /// The cabinet classifier (`combined_mode`).
    pub classifier: *const u8,
    /// The `E8` bytes of the eight calls.
    pub gate_calls: Vec<*const u8>,
    pub wait_search: *const u8,
    /// The slots of [`IMPORTS`], in its order.
    pub slots: Vec<*const u8>,
}

/// Find everything, or say what is missing.
///
/// # Safety
/// `base..base+size` must be a readable, mapped PE image.
pub unsafe fn find(base: *const u8, size: usize) -> Result<Sites, String> {
    let image = std::slice::from_raw_parts(base, size);
    let functions = Functions::read(image).ok_or("no function table")?;
    let one = |text: &str| -> Result<(usize, usize), String> {
        let mut found = functions.using_string(image, base, text)?;
        match (found.pop(), found.pop()) {
            (Some(f), None) => Ok(f),
            _ => Err(format!("{text:?} isn't used by exactly one function")),
        }
    };

    let lib_init = one("THIS MACHINE IS NOT AUTHORIZED. kind=%d")?;
    let update = one("networkOptions/matching_group/current")?;
    let network_init = one("%s:FPV1")?;
    let wait_search = one("E_SUBSTEP_LOCAL_MATCHING_SEARCH_GUEST_CONNECT ERROR. count=%d")?;

    // ArkActor::onInitialize ends in the one call (or jump) to
    // mdx_network_init.
    let mut callers: Vec<(usize, usize)> = branches(image, functions.text.clone())
        .filter(|(_, target)| *target == network_init.0)
        .filter_map(|(at, _)| functions.containing(at))
        .collect();
    callers.dedup();
    let [initialize] = callers[..] else {
        return Err(format!("mdx_network_init has {} callers", callers.len()));
    };

    // The classifier is the function that all three call as often as they
    // should. (Small getters are called as often in one, not in all three.)
    let gates = [initialize, update, lib_init];
    let calls = |f: &(usize, usize), target: usize| -> Vec<usize> {
        branches(image, f.0..f.1)
            .filter(|(at, t)| *t == target && image[*at] == 0xE8)
            .map(|(at, _)| at)
            .collect()
    };
    let mut classifiers: Vec<usize> = branches(image, lib_init.0..lib_init.1)
        .map(|(_, target)| target)
        .filter(|target| {
            gates
                .iter()
                .zip(GATE_CALLS)
                .all(|(f, n)| calls(f, *target).len() == n)
        })
        .collect();
    classifiers.dedup();
    let [classifier] = classifiers[..] else {
        return Err(format!(
            "{} functions fit the cabinet classifier",
            classifiers.len()
        ));
    };
    let gate_calls = gates
        .iter()
        .flat_map(|f| calls(f, classifier))
        .map(|at| base.add(at))
        .collect();

    let imports = import_slots(image).ok_or("no import directory")?;
    let slots = IMPORTS
        .iter()
        .map(|(library, ordinal, name)| {
            imports
                .iter()
                .find(|(l, o, _)| l.eq_ignore_ascii_case(library) && o == ordinal)
                .map(|(_, _, slot)| base.add(*slot))
                .ok_or_else(|| format!("{library} #{ordinal} ({name}) isn't imported"))
        })
        .collect::<Result<_, _>>()?;

    Ok(Sites {
        classifier: base.add(classifier),
        gate_calls,
        wait_search: base.add(wait_search.0),
        slots,
    })
}

fn u32_at(image: &[u8], at: usize) -> Option<usize> {
    let bytes = image.get(at..at + 4)?;
    Some(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize)
}

fn u16_at(image: &[u8], at: usize) -> Option<usize> {
    let bytes = image.get(at..at + 2)?;
    Some(usize::from(u16::from_le_bytes([bytes[0], bytes[1]])))
}

/// RVA and size of a data directory.
fn directory(image: &[u8], index: usize) -> Option<(usize, usize)> {
    let nt = u32_at(image, 0x3C)?;
    let at = nt + 24 + 112 + 8 * index;
    Some((u32_at(image, at)?, u32_at(image, at + 4)?))
}

const UNW_FLAG_CHAININFO: u8 = 4;

/// The function ranges of the exception directory.
struct Functions {
    ranges: Vec<(usize, usize)>,
    text: std::ops::Range<usize>,
}

impl Functions {
    fn read(image: &[u8]) -> Option<Self> {
        let (at, size) = directory(image, 3)?;
        let mut entries: Vec<(usize, usize, usize)> = (at..at + size)
            .step_by(12)
            .map_while(|e| {
                Some((
                    u32_at(image, e)?,
                    u32_at(image, e + 4)?,
                    u32_at(image, e + 8)?,
                ))
            })
            .filter(|(begin, end, _)| begin < end && *end <= image.len())
            .collect();
        entries.sort_unstable();
        let mut ranges: Vec<(usize, usize)> = Vec::with_capacity(entries.len());
        for (begin, end, unwind) in entries {
            // The compiler splits a function whose saved registers vary into
            // pieces, each an entry chained to the first.
            let chained = (image.get(unwind)? >> 3) & UNW_FLAG_CHAININFO != 0;
            match ranges.last_mut() {
                Some(whole) if chained => whole.1 = end,
                _ => ranges.push((begin, end)),
            }
        }
        let text = ranges.first()?.0..ranges.iter().map(|r| r.1).max()?;
        Some(Functions { ranges, text })
    }

    fn containing(&self, at: usize) -> Option<(usize, usize)> {
        let i = self.ranges.partition_point(|r| r.0 <= at).checked_sub(1)?;
        let range = self.ranges[i];
        (at < range.1).then_some(range)
    }

    /// The functions that take the address of exactly this string.
    fn using_string(
        &self,
        image: &[u8],
        base: *const u8,
        text: &str,
    ) -> Result<Vec<(usize, usize)>, String> {
        let needle: Vec<u8> = [&[0], text.as_bytes(), &[0]].concat();
        let finder = aho_corasick::AhoCorasick::new([&needle]).map_err(|e| e.to_string())?;
        let mut functions = Vec::new();
        for hit in finder.find_iter(image) {
            let target = unsafe { base.add(hit.start() + 1) };
            let code = self.text.clone();
            let xrefs =
                unsafe { scanner::scan_lea_xrefs_to(base.add(code.start), code.len(), target) };
            functions.extend(
                xrefs
                    .into_iter()
                    .filter_map(|x| self.containing(x as usize - base as usize)),
            );
        }
        functions.sort_unstable();
        functions.dedup();
        Ok(functions)
    }
}

/// `CALL rel32` and `JMP rel32` in a range: where, and to where. A byte that only
/// looks like one gives a target that is no function's start.
fn branches(
    image: &[u8],
    range: std::ops::Range<usize>,
) -> impl Iterator<Item = (usize, usize)> + '_ {
    let end = range.end.min(image.len().saturating_sub(5));
    (range.start..end).filter_map(move |at| {
        if !matches!(image[at], 0xE8 | 0xE9) {
            return None;
        }
        let rel = i32::from_le_bytes([image[at + 1], image[at + 2], image[at + 3], image[at + 4]]);
        let target = (at as i64 + 5).checked_add(i64::from(rel))?;
        let target = usize::try_from(target).ok()?;
        (target < image.len()).then_some((at, target))
    })
}

/// Every import by ordinal: library, ordinal, the slot's RVA.
fn import_slots(image: &[u8]) -> Option<Vec<(String, u16, usize)>> {
    const BY_ORDINAL: u64 = 1 << 63;
    let (mut descriptor, _) = directory(image, 1)?;
    let mut slots = Vec::new();
    loop {
        // The lookup table: the address table holds addresses once loaded.
        let (lookup, name, table) = (
            u32_at(image, descriptor)?,
            u32_at(image, descriptor + 12)?,
            u32_at(image, descriptor + 16)?,
        );
        if name == 0 {
            return Some(slots);
        }
        let bytes = image.get(name..)?;
        let end = bytes.iter().take(260).position(|b| *b == 0)?;
        let library = String::from_utf8_lossy(&bytes[..end]).into_owned();
        for i in (0..).map(|i| i * 8).take(4096) {
            if lookup == 0 {
                break;
            }
            let entry =
                u32_at(image, lookup + i)? as u64 | (u32_at(image, lookup + i + 4)? as u64) << 32;
            if entry == 0 {
                break;
            }
            if entry & BY_ORDINAL != 0 {
                slots.push((
                    library.clone(),
                    u16_at(image, lookup + i)? as u16,
                    table + i,
                ));
            }
        }
        descriptor += 20;
    }
}
