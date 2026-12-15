//! Byte-shape decoders for `input_manager`'s ark operator seams (coin,
//! service, TEST; sweep G-P0-1) — kept in step with
//! `scripts/sig_harness/ark_check.py`, which runs the same decoders over
//! every ark build offline.
//!
//! The ark reads all three through the `MdxHWIO` object's vtable:
//! `arkMDXGetTestButton` calls the TEST hold slot then the TEST edge slot,
//! `arkGetIOServiceTrigger` / `arkGetIOCoinTrigger` call the service / coin
//! edge slots (each a `CALL qword [reg+disp32]`). Those getters return one
//! byte field (`MOVZX EAX, byte [RCX+off]; RET`) that the IO dispatcher's
//! update rewrites every frame. Credits count from a separate slot that
//! reports the coin counter's delta since the last update
//! (`MOV EAX,[RCX+cur]; SUB EAX,[RCX+cur-4]; MOV [RDX],EAX; XOR EAX,EAX;
//! RET` — the update copies `cur` into `cur-4`, then adds the board delta).
//!
//! Pure (no `crate::` imports); mounted by `scripts/validate_touch_controls.sh`.

/// The `disp32`s of the `CALL/JMP qword [reg+disp32]` (`FF /2` or `FF /4`,
/// mod = 10, no SIB) instructions in `body`, in order — the vtable slots an
/// export wrapper dispatches through. A REX prefix in front is irrelevant
/// to the displacement and is not required.
pub fn vtable_dispatch_disps(body: &[u8]) -> Vec<usize> {
    let mut out = Vec::new();
    let mut i = 0;
    while i + 6 <= body.len() {
        let modrm = body[i + 1];
        let reg = modrm & 0x38;
        if body[i] == 0xFF
            && modrm & 0xC0 == 0x80
            && (reg == 0x10 || reg == 0x20)
            && modrm & 0x07 != 0x04
        {
            let d = u32::from_le_bytes([body[i + 2], body[i + 3], body[i + 4], body[i + 5]]);
            out.push(d as usize);
            i += 6;
        } else {
            i += 1;
        }
    }
    out
}

/// A plausible vtable byte offset.
pub fn plausible_slot(slot: usize) -> bool {
    (0x40..=0x1000).contains(&slot) && slot % 8 == 0
}

/// The field offset of a byte getter `0F B6 81 d32 C3`
/// (`MOVZX EAX, byte [RCX+d32]; RET`).
pub fn byte_getter_offset(body: &[u8]) -> Option<usize> {
    match body {
        [0x0F, 0xB6, 0x81, a, b, c, d, 0xC3, ..] => {
            plausible_field(u32::from_le_bytes([*a, *b, *c, *d]) as usize)
        }
        _ => None,
    }
}

/// The coin counter's CURRENT field of a counter-delta getter
/// `8B 81 cur 2B 81 prev 89 02 33 C0 C3` with `prev == cur - 4`.
pub fn counter_delta_offset(body: &[u8]) -> Option<usize> {
    match body {
        [0x8B, 0x81, a, b, c, d, 0x2B, 0x81, e, f, g, h, 0x89, 0x02, 0x33, 0xC0, 0xC3, ..] => {
            let cur = u32::from_le_bytes([*a, *b, *c, *d]) as usize;
            let prev = u32::from_le_bytes([*e, *f, *g, *h]) as usize;
            (prev + 4 == cur).then_some(cur).and_then(plausible_field)
        }
        _ => None,
    }
}

fn plausible_field(off: usize) -> Option<usize> {
    (0x100..0x4000).contains(&off).then_some(off)
}

/// The operator fields as derived for one boot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OperatorFields {
    /// Edge (trigger) bytes: coin, service, TEST.
    pub coin_edge: usize,
    pub service_edge: usize,
    pub test_edge: usize,
    /// The coin counter's current field (credits count its delta).
    pub coin_counter: usize,
}

impl OperatorFields {
    /// The three edge bytes are distinct and within one 16-byte block (they
    /// sit together in every known layout), and the counter is apart from
    /// them.
    pub fn consistent(&self) -> bool {
        let e = [self.coin_edge, self.service_edge, self.test_edge];
        let lo = e.iter().copied().min().unwrap_or(0);
        let hi = e.iter().copied().max().unwrap_or(0);
        e[0] != e[1]
            && e[1] != e[2]
            && e[0] != e[2]
            && hi - lo < 16
            && !(lo.saturating_sub(4)..hi + 4).contains(&self.coin_counter)
    }
}

/// The TEST *level* byte (`arkMDXGetTestButton`'s first, hold slot: the
/// board's TEST input this update, rewritten every frame — the input /
/// panel checks exit on it held + a SERVICE edge, design R91): a byte field
/// apart from the three edges and the counter, within 0x40 of the TEST edge
/// (`+0x617` vs `+0x608` on every 2026 ark).
pub fn test_level_ok(level: usize, f: &OperatorFields) -> bool {
    plausible_field(level).is_some()
        && level != f.coin_edge
        && level != f.service_edge
        && level != f.test_edge
        && !(f.coin_counter.saturating_sub(4)..f.coin_counter + 4).contains(&level)
        && level.abs_diff(f.test_edge) < 0x40
}

#[cfg(test)]
mod tests {
    use super::*;

    // arkmdxbio2 20260915 export bodies (prefixes, verbatim).
    const TEST_BUTTON: &str = "48895c2408574883ec20488bfa488bd9e82bf5ffff4c8b00488bc841ff90c801000085c00f95c08803e812f5ffff4c8b00488bc841ff9060010000488b5c243085c00f95c0880733c04883c4205fc3";
    const SERVICE: &str = "40534883ec208b054cf9d300488bd9a801751a83c80189053cf9d300e81f4bffff488d0d38960c00e8f7370900488b052ceed300488d0d85e8d3004885c0480f45c8488b01ff907001000033c985c00f95c133c0890b4883c4205bc3";

    fn hex(s: &str) -> Vec<u8> {
        (0..s.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&s[i..i + 2], 16).expect("hex"))
            .collect()
    }

    #[test]
    fn test_button_dispatches_hold_then_edge() {
        assert_eq!(vtable_dispatch_disps(&hex(TEST_BUTTON)), vec![0x1c8, 0x160]);
    }

    #[test]
    fn the_test_level_sits_beside_the_edges() {
        let f = OperatorFields {
            coin_edge: 0x60a,
            service_edge: 0x609,
            test_edge: 0x608,
            coin_counter: 0x90c,
        };
        // The 20260915 hold getter: `MOVZX EAX, byte [RCX+0x617]; RET`.
        let level = byte_getter_offset(&hex("0fb68117060000c3")).unwrap();
        assert_eq!(level, 0x617);
        assert!(test_level_ok(level, &f));
        for bad in [0x608, 0x609, 0x60a, 0x90c, 0x910, 0x700, 0x80] {
            assert!(!test_level_ok(bad, &f), "{bad:#x}");
        }
    }

    #[test]
    fn trigger_exports_dispatch_once_without_rex() {
        assert_eq!(vtable_dispatch_disps(&hex(SERVICE)), vec![0x170]);
        // REX-prefixed tail jump (`49 FF A2 d32`) and a CALL [RIP] (mod 00)
        // that must not count.
        let body = [0xFF, 0x15, 1, 2, 3, 4, 0x49, 0xFF, 0xA2, 0x08, 0x03, 0, 0];
        assert_eq!(vtable_dispatch_disps(&body), vec![0x308]);
        // SIB form (rm = 100) is not a plain [reg+disp32].
        assert!(vtable_dispatch_disps(&[0xFF, 0x94, 0x24, 1, 0, 0, 0]).is_empty());
        assert!(plausible_slot(0x178) && !plausible_slot(0x17c) && !plausible_slot(0x20));
    }

    #[test]
    fn byte_getters_decode_their_field() {
        assert_eq!(
            byte_getter_offset(&hex("0fb68108060000c3cccc")),
            Some(0x608)
        );
        assert_eq!(byte_getter_offset(&hex("0fb6810a060000c3")), Some(0x60a));
        // 20250805's service slot is a different function.
        assert_eq!(byte_getter_offset(&hex("4883ec28488b014c8d4c2430")), None);
        assert_eq!(byte_getter_offset(&hex("0fb68108060000c2")), None);
        assert_eq!(
            byte_getter_offset(&hex("0fb68108000000c3")),
            None,
            "implausible"
        );
    }

    #[test]
    fn the_counter_delta_getter_decodes_the_current_field() {
        let body = hex("8b810c0900002b8108090000890233c0c3cccc");
        assert_eq!(counter_delta_offset(&body), Some(0x90c));
        // 20250805 shape: same, other fields.
        let old = hex("8b81040700002b8100070000890233c0c3");
        assert_eq!(counter_delta_offset(&old), Some(0x704));
        // prev must be cur - 4.
        let wrong = hex("8b810c0900002b8100090000890233c0c3");
        assert_eq!(counter_delta_offset(&wrong), None);
        assert_eq!(counter_delta_offset(&body[..10]), None);
    }

    #[test]
    fn field_sets_are_checked_for_consistency() {
        let f = OperatorFields {
            coin_edge: 0x60a,
            service_edge: 0x609,
            test_edge: 0x608,
            coin_counter: 0x90c,
        };
        assert!(f.consistent());
        assert!(!OperatorFields {
            service_edge: 0x608,
            ..f
        }
        .consistent());
        assert!(!OperatorFields {
            coin_edge: 0x700,
            ..f
        }
        .consistent());
        assert!(!OperatorFields {
            coin_counter: 0x60c,
            ..f
        }
        .consistent());
    }
}
