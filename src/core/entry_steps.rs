//! The e-amusement entry window's step table (touch Step 18; design §4.6 v3).
//!
//! `EAmEntryWindowActor::onUpdate` (primary-vtable slot 6; 0x88560
//! @20260915) builds `EntryStep steps[68] = { fn, time, name }` on its
//! stack every frame, then runs `steps[scene_state.state()]` — the index is
//! the ark entry-flow scene of the window's pad. [`parse_table`] reads the
//! table back from the code that builds it: from the prologue's frame
//! relation ([`frame_delta`]) and the strict instruction forms the builder
//! uses (`LEA r64,[rip+d32]`, register / immediate stores to `[RSP+d]` /
//! `[RBP+d]`), the function stored in every slot. [`check_layout`] then
//! fingerprints it: the slots that share a function must be the groups the
//! ark ids imply (clip steps, mode select, terminate guides, connection
//! errors, PASELI results, the `return_true` filler) and the single steps
//! must all differ — so a build whose numbering moved fails closed instead
//! of mapping a touch onto the wrong step. Ids 4 / 5 (new pass: sign-up vs
//! transfer, transfer info) are `return_true` on 20250805 and live steps on
//! 20260224+; the live-step mask records which.
//!
//! Every supported build (20250805 … 20261124) shows the same partition
//! (offline parse, 2026-12-15).
//!
//! Pure and `crate::`-free (`scripts/validate_signatures.sh` mounts it with
//! `signatures.rs`; `scripts/validate_touch_controls.sh` runs its tests).

/// Slots in the table.
pub const STEP_COUNT: usize = 68;
/// Bytes per `EntryStep`.
pub const STRIDE: i64 = 0x18;

/// `update_entryflow_noentry`.
pub const ID_NOENTRY: usize = 0;
/// `update_entryflow_eapass_wait` (login options / reader / 2D code).
pub const ID_EAPASS_WAIT: usize = 1;
/// `update_new_eapass_select_flow` (sign-up vs transfer).
pub const ID_NEW_PASS_SELECT: usize = 4;
/// `transfer_window_step`.
pub const ID_TRANSFER: usize = 5;
/// `update_entryflow_agreement`.
pub const ID_AGREEMENT: usize = 14;
/// `update_entry_dancer_name` (the name keyboard).
pub const ID_DANCER_NAME: usize = 63;
/// `eam_entry_window_actor_update_select_region`.
pub const ID_REGION: usize = 64;

/// The dancer-name keyboard's key table (`name_keyboard_chars`) as every
/// supported build has it; `derive_eam_name` checks the build's copy
/// against it (the touch controller's `keyboard_walk::KEY_CHARS` is pinned
/// to it).
pub const NAME_KEY_CHARS: &[u8; 50] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZnnnn0123456789?!$&-. bee";
/// The keys' word table (`sceawi_name_key_word_<word>`), `""` = null.
pub const NAME_KEY_WORDS: [&str; 50] = [
    "a",
    "b",
    "c",
    "d",
    "e",
    "f",
    "g",
    "h",
    "i",
    "j",
    "k",
    "l",
    "m",
    "n",
    "o",
    "p",
    "q",
    "r",
    "s",
    "t",
    "u",
    "v",
    "w",
    "x",
    "y",
    "z",
    "",
    "",
    "",
    "",
    "0",
    "1",
    "2",
    "3",
    "4",
    "5",
    "6",
    "7",
    "8",
    "9",
    "question",
    "exclamation",
    "dollar",
    "ampersand",
    "hyphen",
    "dot",
    "blank",
    "",
    "",
    "",
];

/// Ids that run `return_true` on every build.
pub const RETURN_TRUE_IDS: [usize; 23] = [
    23, 24, 25, 26, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 51, 52, 53, 55, 56, 57, 65, 66,
];
/// Ids that share one function each group.
pub const SHARED_GROUPS: [&[usize]; 6] = [
    &[2, 7, 11, 12],                           // clip_in_step
    &[3, 8, 13],                               // clip_in_out_step
    &[21, 22],                                 // MODESELECT
    &[39, 40, 41],                             // e-pass terminate guides
    &[42, 43, 44, 45, 46, 47, 54, 58, 59, 67], // connection / id errors
    &[20, 48, 49, 50],                         // PASELI results
];
/// Ids with a function of their own on every build.
pub const SINGLE_IDS: [usize; 17] = [
    0, 1, 6, 9, 10, 14, 15, 16, 17, 18, 19, 27, 60, 61, 62, 63, 64,
];
/// Ids that are `return_true` on 20250805 and single steps later.
pub const FAMILY_IDS: [usize; 2] = [ID_NEW_PASS_SELECT, ID_TRANSFER];

/// The checked table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StepLayout {
    /// The `return_true` filler's address.
    pub return_true: usize,
    /// Bit `i` set = id `i` runs a step of its own (not `return_true`).
    pub live: u128,
    /// The functions of the ids the touch layer reads further.
    pub noentry: usize,
    pub eapass_wait: usize,
    /// `None` on builds without the new-pass flow (20250805).
    pub new_pass_select: Option<usize>,
    pub agreement: usize,
    pub dancer_name: usize,
    pub region: usize,
}

impl StepLayout {
    pub fn is_live(&self, id: usize) -> bool {
        id < STEP_COUNT && self.live & (1u128 << id) != 0
    }
}

/// `RBP − RSP` after a `MOV RAX,RSP; PUSH …; LEA RBP,[RAX+d]; SUB RSP,n`
/// prologue (the LEA may sit anywhere among the pushes).
pub fn frame_delta(code: &[u8]) -> Option<i64> {
    if code.get(..3)? != [0x48, 0x8B, 0xC4] {
        return None;
    }
    let mut i = 3;
    let mut pushes = 0i64;
    let mut rbp: Option<i64> = None;
    for _ in 0..16 {
        let b0 = *code.get(i)?;
        let b1 = code.get(i + 1).copied();
        match (b0, b1) {
            (0x50..=0x57, _) => {
                pushes += 1;
                i += 1;
            }
            (0x41, Some(0x50..=0x57)) => {
                pushes += 1;
                i += 2;
            }
            // LEA RBP,[RAX+disp32] / [RAX+disp8]
            (0x48, Some(0x8D)) if code.get(i + 2) == Some(&0xA8) => {
                rbp = Some(i64::from(rd_i32(code, i + 3)?));
                i += 7;
            }
            (0x48, Some(0x8D)) if code.get(i + 2) == Some(&0x68) => {
                rbp = Some(i64::from(*code.get(i + 3)? as i8));
                i += 4;
            }
            // SUB RSP,imm32 / imm8
            (0x48, Some(0x81)) if code.get(i + 2) == Some(&0xEC) => {
                let n = i64::from(rd_i32(code, i + 3)?);
                return rbp.map(|d| d + 8 * pushes + n);
            }
            (0x48, Some(0x83)) if code.get(i + 2) == Some(&0xEC) => {
                let n = i64::from(*code.get(i + 3)? as i8);
                return rbp.map(|d| d + 8 * pushes + n);
            }
            _ => return None,
        }
    }
    None
}

fn rd_i32(code: &[u8], at: usize) -> Option<i32> {
    let b = code.get(at..at + 4)?;
    Some(i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

/// One decoded builder instruction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Insn {
    /// `LEA reg,[rip+d32]` → absolute target.
    Lea { reg: usize, target: usize },
    /// A qword register store to the frame (offset from the final RSP).
    StoreReg { off: i64, reg: usize },
    /// A dword store (register or immediate): skipped.
    StoreDword,
}

/// The memory operand `[RSP+d]` / `[RBP+d]` at `code[i]` (the ModRM
/// byte): (frame offset from the final RSP, bytes after the ModRM incl.
/// SIB and displacement).
fn frame_operand(code: &[u8], i: usize, delta: i64) -> Option<(i64, usize, u8)> {
    let modrm = *code.get(i)?;
    let md = modrm >> 6;
    let rm = modrm & 7;
    let reg = (modrm >> 3) & 7;
    let (base, sib) = match rm {
        4 => {
            if *code.get(i + 1)? != 0x24 {
                return None;
            }
            (0i64, 1usize)
        }
        5 => (delta, 0usize),
        _ => return None,
    };
    let (disp, n) = match md {
        1 => (i64::from(*code.get(i + 1 + sib)? as i8), 1usize),
        2 => (i64::from(rd_i32(code, i + 1 + sib)?), 4usize),
        _ => return None,
    };
    Some((base + disp, sib + n, reg))
}

/// Decode the builder instruction at `code[i]`: (instruction, length).
fn decode(code: &[u8], i: usize, va: usize, delta: i64) -> Option<(Insn, usize)> {
    let b0 = *code.get(i)?;
    let (rex, j) = if (0x40..=0x4F).contains(&b0) {
        (b0, i + 1)
    } else {
        (0, i)
    };
    let op = *code.get(j)?;
    let rex_w = rex & 8 != 0;
    let rex_r = usize::from(rex & 4 != 0) << 3;
    if rex & 3 != 0 {
        // REX.X / REX.B never appear in these forms.
        return None;
    }
    match op {
        0x8D if rex_w => {
            let modrm = *code.get(j + 1)?;
            if modrm & 0xC7 != 0x05 {
                return None;
            }
            let disp = i64::from(rd_i32(code, j + 2)?);
            let len = j + 6 - i;
            let next = va.checked_add(i + len)? as i64;
            let target = usize::try_from(next.checked_add(disp)?).ok()?;
            let reg = usize::from((modrm >> 3) & 7) | rex_r;
            Some((Insn::Lea { reg, target }, len))
        }
        0x89 => {
            let (off, n, reg) = frame_operand(code, j + 1, delta)?;
            let len = j + 2 + n - i;
            if rex_w {
                Some((
                    Insn::StoreReg {
                        off,
                        reg: usize::from(reg) | rex_r,
                    },
                    len,
                ))
            } else {
                Some((Insn::StoreDword, len))
            }
        }
        0xC7 if !rex_w && rex == 0 => {
            let (_, n, reg) = frame_operand(code, j + 1, delta)?;
            if reg != 0 {
                return None;
            }
            Some((Insn::StoreDword, j + 2 + n + 4 - i))
        }
        _ => None,
    }
}

/// Decode `code[start..]` strictly to its end: every qword frame store
/// with the stored register's value (`None` = not set by a LEA of the
/// run); `None` when an instruction does not decode or the run does not
/// end exactly at `code.len()`.
fn run(code: &[u8], start: usize, va: usize, delta: i64) -> Option<Vec<(i64, Option<usize>)>> {
    let mut regs: [Option<usize>; 16] = [None; 16];
    let mut stores = Vec::new();
    let mut i = start;
    while i < code.len() {
        let (insn, len) = decode(code, i, va, delta)?;
        match insn {
            Insn::Lea { reg, target } => {
                if let Some(r) = regs.get_mut(reg) {
                    *r = Some(target);
                }
            }
            Insn::StoreReg { off, reg } => stores.push((off, regs.get(reg).copied().flatten())),
            Insn::StoreDword => {}
        }
        i += len;
    }
    (i == code.len()).then_some(stores)
}

/// The step functions of the table whose builder is `code` (the bytes from
/// the onUpdate entry up to its dispatch, loaded at `va`): `delta` from
/// [`frame_delta`], `module` = the image range a step function must lie
/// in. The builder is the longest strictly decodable run ending at the
/// dispatch; its qword stores must be the `fn` (+0) and `name` (+0x10)
/// fields of exactly [`STEP_COUNT`] slots at [`STRIDE`], every `fn` a
/// LEA'd address inside `module`.
pub fn parse_table(
    code: &[u8],
    va: usize,
    delta: i64,
    module: (usize, usize),
) -> Option<Vec<usize>> {
    let stores = (0..code.len()).find_map(|s| run(code, s, va, delta))?;
    let base = stores.iter().map(|(o, _)| *o).min()?;
    let mut slots: Vec<Option<usize>> = vec![None; STEP_COUNT];
    for (off, v) in stores {
        let rel = off - base;
        match rel % STRIDE {
            0 => {}
            0x10 => continue,
            _ => return None,
        }
        let f = v.filter(|f| *f >= module.0 && *f < module.1)?;
        let idx = usize::try_from(rel / STRIDE).ok()?;
        let slot = slots.get_mut(idx)?;
        if slot.is_some_and(|old| old != f) {
            return None;
        }
        *slot = Some(f);
    }
    slots.into_iter().collect()
}

/// Fingerprint a parsed table against the ark entry-flow layout (see the
/// module doc).
pub fn check_layout(fns: &[usize]) -> Option<StepLayout> {
    if fns.len() != STEP_COUNT {
        return None;
    }
    let at = |i: usize| fns.get(i).copied();
    let rt = at(RETURN_TRUE_IDS[0])?;
    if RETURN_TRUE_IDS.iter().any(|&i| at(i) != Some(rt)) {
        return None;
    }
    let mut owners: Vec<usize> = Vec::new();
    for group in SHARED_GROUPS {
        let f = at(group[0])?;
        if group.iter().any(|&i| at(i) != Some(f)) {
            return None;
        }
        owners.push(f);
    }
    for &i in &SINGLE_IDS {
        owners.push(at(i)?);
    }
    let legacy = FAMILY_IDS.iter().all(|&i| at(i) == Some(rt));
    if !legacy {
        for &i in &FAMILY_IDS {
            owners.push(at(i)?);
        }
    }
    for (k, f) in owners.iter().enumerate() {
        if *f == rt || owners.iter().skip(k + 1).any(|g| g == f) {
            return None;
        }
    }
    let mut live = 0u128;
    for (i, f) in fns.iter().enumerate() {
        if *f != rt {
            live |= 1u128 << i;
        }
    }
    Some(StepLayout {
        return_true: rt,
        live,
        noentry: at(ID_NOENTRY)?,
        eapass_wait: at(ID_EAPASS_WAIT)?,
        new_pass_select: (!legacy).then(|| at(ID_NEW_PASS_SELECT)).flatten(),
        agreement: at(ID_AGREEMENT)?,
        dancer_name: at(ID_DANCER_NAME)?,
        region: at(ID_REGION)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A table shaped like every supported build: id → a fake function.
    fn table(legacy: bool) -> Vec<usize> {
        let rt = 0x1000;
        let mut t = vec![0usize; STEP_COUNT];
        for &i in &RETURN_TRUE_IDS {
            t[i] = rt;
        }
        for (g, ids) in SHARED_GROUPS.iter().enumerate() {
            for &i in *ids {
                t[i] = 0x2000 + g * 0x10;
            }
        }
        for (k, &i) in SINGLE_IDS.iter().enumerate() {
            t[i] = 0x3000 + k * 0x10;
        }
        for (k, &i) in FAMILY_IDS.iter().enumerate() {
            t[i] = if legacy { rt } else { 0x4000 + k * 0x10 };
        }
        t
    }

    #[test]
    fn layout_current_family() {
        let t = table(false);
        let l = check_layout(&t).expect("layout");
        assert_eq!(l.return_true, 0x1000);
        assert!(l.is_live(ID_NEW_PASS_SELECT) && l.is_live(ID_TRANSFER));
        assert!(l.is_live(0) && l.is_live(63) && l.is_live(67));
        assert!(!l.is_live(23) && !l.is_live(65) && !l.is_live(68));
        assert_eq!(l.new_pass_select, Some(t[4]));
        assert_eq!(l.eapass_wait, t[1]);
        assert_eq!(l.agreement, t[14]);
        assert_eq!(l.noentry, t[0]);
        assert_eq!(l.dancer_name, t[63]);
        assert_eq!(l.region, t[64]);
        assert!(SINGLE_IDS.contains(&ID_DANCER_NAME) && SINGLE_IDS.contains(&ID_REGION));
    }

    #[test]
    fn name_tables_agree() {
        for (i, w) in NAME_KEY_WORDS.iter().enumerate() {
            let c = NAME_KEY_CHARS[i];
            assert_eq!(w.is_empty(), matches!(c, b'n' | b'b' | b'e'), "cell {i}");
        }
    }

    #[test]
    fn layout_legacy_family() {
        let l = check_layout(&table(true)).expect("layout");
        assert!(!l.is_live(4) && !l.is_live(5));
        assert_eq!(l.new_pass_select, None);
    }

    #[test]
    fn layout_rejects_moved_numbering() {
        // An id shifted by one: a single step lands in the filler run.
        let mut t = table(false);
        t.swap(27, 28);
        assert_eq!(check_layout(&t), None);
        // Two single steps share a function.
        let mut t = table(false);
        t[9] = t[10];
        assert_eq!(check_layout(&t), None);
        // A group split.
        let mut t = table(false);
        t[43] = 0x9999;
        assert_eq!(check_layout(&t), None);
        // One family id live, the other filler.
        let mut t = table(false);
        t[5] = 0x1000;
        assert_eq!(check_layout(&t), None);
        // Wrong length.
        assert_eq!(check_layout(&table(false)[..67]), None);
    }

    #[test]
    fn groups_cover_every_id_once() {
        let mut seen = [0u8; STEP_COUNT];
        for &i in RETURN_TRUE_IDS
            .iter()
            .chain(SHARED_GROUPS.iter().flat_map(|g| g.iter()))
            .chain(SINGLE_IDS.iter())
            .chain(FAMILY_IDS.iter())
        {
            seen[i] += 1;
        }
        assert!(seen.iter().all(|&n| n == 1), "{seen:?}");
    }

    #[test]
    fn prologue_delta() {
        let mut code = vec![
            0x48, 0x8B, 0xC4, 0x55, 0x57, 0x41, 0x54, 0x41, 0x55, 0x41, 0x56,
        ];
        code.extend([0x48, 0x8D, 0xA8, 0x08, 0xFA, 0xFF, 0xFF]); // lea rbp,[rax-0x5f8]
        code.extend([0x48, 0x81, 0xEC, 0xD0, 0x06, 0x00, 0x00]); // sub rsp,0x6d0
        assert_eq!(frame_delta(&code), Some(0x100));
        assert_eq!(frame_delta(&code[1..]), None);
        // An unexpected instruction before the SUB.
        let mut bad = code.clone();
        bad.insert(11, 0x90);
        assert_eq!(frame_delta(&bad), None);
    }

    /// Assemble a builder: `LEA reg,[rip→f]` + stores, slot `i` at
    /// `RBP-0xb0+i*0x18` (= `RSP+0x50+…` with delta 0x100), the first two
    /// slots through RSP as the real builder does.
    fn builder(fns: &[usize], va: usize, delta: i64) -> Vec<u8> {
        let mut code = vec![0x48, 0x8B, 0x03, 0xFF, 0x10]; // mov rax,[rbx]; call [rax] (not decodable)
        let base_rsp: i64 = 0x50;
        for (k, &f) in fns.iter().enumerate() {
            // lea r11,[rip+d] (4C 8D 1D d32)
            let at = code.len();
            let next = va + at + 7;
            let d = f as i64 - next as i64;
            code.extend([0x4C, 0x8D, 0x1D]);
            code.extend((d as i32).to_le_bytes());
            let off = base_rsp + k as i64 * STRIDE;
            if k < 2 {
                // mov [rsp+d8],r11 (4C 89 5C 24 d8)
                code.extend([0x4C, 0x89, 0x5C, 0x24, off as u8]);
                // mov dword [rsp+d8+8],r13d (44 89 6C 24 d8)
                code.extend([0x44, 0x89, 0x6C, 0x24, (off + 8) as u8]);
            } else {
                let d = off - delta;
                // mov [rbp+d32],r11 (4C 89 9D d32)
                code.extend([0x4C, 0x89, 0x9D]);
                code.extend((d as i32).to_le_bytes());
                // mov dword [rbp+d32+8],imm32 (C7 85 d32 imm32)
                code.extend([0xC7, 0x85]);
                code.extend(((d + 8) as i32).to_le_bytes());
                code.extend(0x14u32.to_le_bytes());
            }
        }
        code
    }

    #[test]
    fn parse_round_trip() {
        let va = 0x1_8000_0000usize;
        let t: Vec<usize> = table(false).iter().map(|f| va + 0x10_0000 + f).collect();
        let code = builder(&t, va, 0x100);
        let module = (va, va + 0x40_0000);
        let got = parse_table(&code, va, 0x100, module).expect("parsed");
        assert_eq!(got, t);
        assert!(check_layout(&got).is_some());
        // A wrong frame delta misplaces the RBP slots.
        assert_eq!(parse_table(&code, va, 0x108, module), None);
        // Targets outside the module are not step functions.
        assert_eq!(parse_table(&code, va, 0x100, (va, va + 0x1000)), None);
        // A trailing undecodable byte (the run must end at the dispatch).
        let mut tail = code.clone();
        tail.push(0x90);
        assert_eq!(parse_table(&tail, va, 0x100, module), None);
        // A missing slot.
        let short = builder(&t[..67], va, 0x100);
        assert_eq!(parse_table(&short, va, 0x100, module), None);
    }
}
