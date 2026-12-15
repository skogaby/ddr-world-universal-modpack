#!/usr/bin/env python3
"""arkmdxbio2 export-wrapper vtable-slot derivation, cross-build.

Mirrors `input_manager::derive_vtable_slot_from_export` +
`derive_ark_vtable_slots` (src/services/input_manager.rs) byte-for-byte in
Python and runs them over every `arkmdxbio2*.dll` in a directory. The Rust
side has no host harness (input_manager pulls in the Windows detour
machinery), so this port is the offline check — KEEP THE TWO IN STEP.

The 2026-09-03 regression this guards against: the Rust helper accepted
only a `41` REX byte, but `arkMDXGet10Key` tail-jumps with `49 FF A2 d32`
(REX.WB), so the 10-key slot never derived on ANY ark and every injection
detour (pinpad 0-0-0, menu bytes, card-in, stage panels) was silently
withheld cabinet-wide.

It also mirrors `input_manager::derive_operator_fields` (decoders in
src/services/ark_operator_logic.rs): the coin / service / TEST edge bytes and
the coin counter, decoded from the export wrappers' vtable dispatches and the
MdxHWIO getters (the vtable found statically through its RTTI; the DLL reads
the live one). They must derive on every ark whose layout is the verified
one (the IO-dispatcher seam they ride); elsewhere they are reported only.

And it mirrors `services::ark_test_menu`'s anchors (decoders in
src/services/ark_test_menu_logic.rs): the ArkTestModeInstance global (A1:
`LEA R11,[RBX+0x30]; MOV [rip],R11`), the current-node field (the update's
cursor dispatch `MOV RDX,[RBX+node]`, cross-checked against virtual_4's node
stores), the instance's RTTI vtable, and that the ark imports the five
libavs property exports (by ordinal) the service calls. Required on every ark.

Usage: ark_check.py --dir ~/Desktop/ddr_modules
Exit 0 when every ark derives a plausible, mutually consistent slot set.
"""
from __future__ import annotations

import argparse
import sys
from pathlib import Path

import struct

import pefile

EXPORTS = [
    "arkMDXGet10Key",
    "arkMDXGetPanelUp",
    "arkMDXGetPanelDown",
    "arkMDXGetPanelLeft",
    "arkMDXGetPanelRight",
]
# The MdxHWIO field map input_manager's dispatcher detour was RE'd against.
VERIFIED = [0x308, 0x310, 0x318, 0x320, 0x328]
# Every ark export name the DLL resolves (grep'd from src/); each must exist.
USED_EXPORTS = [
    "arkMDXGetStart", "arkMDXGetUp", "arkMDXGetDown", "arkMDXGetLeft",
    "arkMDXGetRight", "arkMDXGet10Key", "arkMDXGetPanelUp", "arkMDXGetPanelDown",
    "arkMDXGetPanelLeft", "arkMDXGetPanelRight",
    # services::cabinet (machine type, region, language, the ark mode: 4 = the
    # test / operator menu, touch_controls' operator widgets).
    "arkMDXGetMachineType", "arkMDXGetLicenceKeyVersion", "arkMDXGetGameOptionsLanguage",
    "arkGetCurrentMode",
    # input_manager's operator pulses (coin / service / TEST, sweep G-P0-1).
    "arkMDXGetTestButton", "arkGetIOServiceTrigger", "arkGetIOCoinTrigger",
]


def derive_slot(body: bytes) -> int | None:
    """Port of `derive_vtable_slot_from_export`."""
    for i in range(len(body) - 7):
        if (body[i] & 0xF1) != 0x41 or body[i + 1] != 0xFF:
            continue
        modrm = body[i + 2]
        if (modrm & 0xC0) == 0x80 and (modrm & 0x38) in (0x10, 0x20) and (modrm & 7) != 4:
            return int.from_bytes(body[i + 3 : i + 7], "little")
    return None


def derive_slots(image: bytes, exports: dict[str, int]) -> list[int] | None:
    """Port of `derive_ark_vtable_slots` (returns [tenkey, up, down, left, right])."""
    slots = []
    for name in EXPORTS:
        rva = exports.get(name)
        if rva is None:
            return None
        s = derive_slot(image[rva : rva + 0x80])
        if s is None:
            return None
        slots.append(s)
    plausible = lambda s: 0x40 <= s <= 0x1000 and s % 8 == 0
    if not all(plausible(s) for s in slots):
        return None
    panels = slots[1:]
    if any(panels[i + 1] != panels[i] + 8 for i in range(3)) or slots[0] in panels:
        return None
    return slots


def dispatch_disps(body: bytes) -> list[int]:
    """Port of `ark_operator_logic::vtable_dispatch_disps`."""
    out, i = [], 0
    while i + 6 <= len(body):
        modrm = body[i + 1]
        if (body[i] == 0xFF and (modrm & 0xC0) == 0x80 and (modrm & 0x38) in (0x10, 0x20)
                and (modrm & 7) != 4):
            out.append(int.from_bytes(body[i + 2 : i + 6], "little"))
            i += 6
        else:
            i += 1
    return out


def plausible_field(off: int) -> int | None:
    return off if 0x100 <= off < 0x4000 else None


def byte_getter_offset(body: bytes) -> int | None:
    """Port of `ark_operator_logic::byte_getter_offset`."""
    if len(body) >= 8 and body[:3] == b"\x0f\xb6\x81" and body[7] == 0xC3:
        return plausible_field(int.from_bytes(body[3:7], "little"))
    return None


def counter_delta_offset(body: bytes) -> int | None:
    """Port of `ark_operator_logic::counter_delta_offset`."""
    if (len(body) >= 17 and body[:2] == b"\x8b\x81" and body[6:8] == b"\x2b\x81"
            and body[12:17] == bytes.fromhex("890233c0c3")):
        cur = int.from_bytes(body[2:6], "little")
        prev = int.from_bytes(body[8:12], "little")
        return plausible_field(cur) if prev + 4 == cur else None
    return None


def mdxhwio_vtable(pe: pefile.PE, image: bytes) -> int | None:
    """RVA of MdxHWIO's primary vtable (RTTI: type descriptor -> COL -> vtable)."""
    return rtti_vtable(pe, image, b".?AVMdxHWIO@@")


def rtti_vtable(pe: pefile.PE, image: bytes, rtti: bytes) -> int | None:
    """RVA of a class's primary vtable (RTTI: type descriptor -> COL -> vtable)."""
    base = pe.OPTIONAL_HEADER.ImageBase
    name = image.find(rtti + b"\0")
    if name < 0:
        return None
    td = name - 0x10
    i = 0
    while (i := image.find(struct.pack("<I", td), i + 1)) >= 0:
        col = i - 0xC
        sig, off = struct.unpack_from("<II", image, col)
        if sig == 1 and off == 0 and struct.unpack_from("<I", image, col + 0x14)[0] == col:
            ref = image.find(struct.pack("<Q", base + col))
            return ref + 8 if ref >= 0 else None
    return None


def derive_operator(pe: pefile.PE, image: bytes, exports: dict[str, int]) -> dict | None:
    """Port of `input_manager::derive_operator_fields`."""
    vt = mdxhwio_vtable(pe, image)
    if vt is None:
        return None
    base = pe.OPTIONAL_HEADER.ImageBase

    def slot_body(slot: int, n: int) -> bytes | None:
        if not (0x40 <= slot <= 0x1000 and slot % 8 == 0):
            return None
        f = struct.unpack_from("<Q", image, vt + slot)[0] - base
        return image[f : f + n] if 0 <= f < len(image) - n else None

    def disps(name: str) -> list[int]:
        rva = exports.get(name)
        return [] if rva is None else dispatch_disps(image[rva : rva + 0x80])

    test, service, coin = disps("arkMDXGetTestButton"), disps("arkGetIOServiceTrigger"), disps("arkGetIOCoinTrigger")
    if len(test) < 2 or not service or not coin:
        return None
    edge = lambda slot: byte_getter_offset(slot_body(slot, 8) or b"")
    counters = [c for k in range(1, 0x90) if (c := counter_delta_offset(slot_body(k * 8, 17) or b"")) is not None]
    f = {"coin": edge(coin[0]), "service": edge(service[0]), "test": edge(test[1]),
         "counter": counters[0] if len(counters) == 1 else None,
         "slots": (coin[0], service[0], test[1])}
    if None in (f["coin"], f["service"], f["test"], f["counter"]):
        return None
    e = [f["coin"], f["service"], f["test"]]
    lo, hi = min(e), max(e)
    if len(set(e)) != 3 or hi - lo >= 16 or lo - 4 <= f["counter"] < hi + 4:
        return None
    # Port of `ark_operator_logic::test_level_ok`: the TEST level byte from
    # arkMDXGetTestButton's hold slot (optional; held-TEST combinations).
    lv = edge(test[0])
    ok = (lv is not None and lv not in e and not (f["counter"] - 4 <= lv < f["counter"] + 4)
          and abs(lv - f["test"]) < 0x40)
    f["test_level"] = lv if ok else None
    return f


# Port of src/services/ark_test_menu_logic.rs.
INSTANCE_STORE = "4C 8D 5B 30 4C 89 1D ?? ?? ?? ??"
CURSOR_DISPATCH = "48 8B 05 ?? ?? ?? ?? 33 FF 48 85 C0 74 ?? 8B B8 ?? ?? 00 00 85 FF 74"
NODE_STORES = "48 89 83 ?? ?? 00 00 48 89 83 ?? ?? 00 00 48 89 83 ?? ?? 00 00 48 8B CB E8"
NODE_READ_WINDOW = 0x40
PROPERTY_FAMILIES = [("XCnbrep7", "XCnbrep700013c"), ("XCgsqzn0", None)]
PROPERTY_SUFFIXES = ["0000a1", "0000a7", "0000a8", "0000ab", "0000ac"]


def find_all(image: bytes, pattern: str) -> list[int]:
    import re
    rx = re.compile(b"".join(b"." if t == "??" else re.escape(bytes([int(t, 16)]))
                             for t in pattern.split()), re.S)
    return [m.start() for m in rx.finditer(image)]


def derive_test_menu(image: bytes) -> tuple[dict | None, str]:
    """Port of `ark_test_menu_logic::derive`."""
    s = find_all(image, INSTANCE_STORE)
    if len(s) != 1:
        return None, "instance store"
    store = s[0]
    cb = image[store + 3]
    glob = store + 11 + struct.unpack_from("<i", image, store + 7)[0]
    if glob >= len(image):
        return None, "instance global outside the image"
    h = find_all(image, CURSOR_DISPATCH)
    if len(h) != 1:
        return None, "cursor dispatch"
    frm = h[0] + len(CURSOR_DISPATCH.split())
    w = image[frm : frm + NODE_READ_WINDOW]
    r = w.find(b"\x48\x8b\x93")
    if r < 0 or r + 7 > len(w):
        return None, "node read"
    node = struct.unpack_from("<I", w, r + 3)[0]
    n = find_all(image, NODE_STORES)
    if len(n) != 1:
        return None, "node stores"
    if struct.unpack_from("<I", image, n[0] + 10)[0] != node:
        return None, "node field disagrees with the node stores"
    if not (0x100 <= node < 0x400) or cb >= node:
        return None, "implausible field offsets"
    return {"global": glob, "callbacks": cb, "node": node}, ""


def avs_ordinals(directory: Path) -> dict[str, int]:
    for p in [directory / "libavs-win64.dll", *directory.glob("*/libavs-win64.dll")]:
        if p.exists():
            pe = pefile.PE(str(p))
            return {e.name.decode(): e.ordinal for e in pe.DIRECTORY_ENTRY_EXPORT.symbols if e.name}
    return {}


def property_imports(pe: pefile.PE, ordinals: dict[str, int]) -> str | None:
    """The family whose five property exports the ark imports, else None."""
    imported = set()
    for e in getattr(pe, "DIRECTORY_ENTRY_IMPORT", []):
        if e.dll.lower().startswith(b"libavs-win64.dll"):
            for i in e.imports:
                imported.add(i.ordinal if i.name is None else ordinals.get(i.name.decode()))
    for prefix, unique in PROPERTY_FAMILIES:
        if unique and unique not in ordinals:
            continue
        names = [prefix + s for s in PROPERTY_SUFFIXES]
        if all(n in ordinals and ordinals[n] in imported for n in names):
            return prefix
    return None


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--dir", required=True, type=Path)
    args = ap.parse_args()
    d = Path(str(args.dir).replace("~", str(Path.home())))
    arks = sorted(list(d.glob("arkmdxbio2*.dll")) + list(d.glob("*/arkmdxbio2*.dll")))
    if not arks:
        print("  (no arkmdxbio2*.dll found — ark leg skipped)")
        return 0
    print("-" * 78)
    print("ARKMDXBIO2 EXPORT-WRAPPER VTABLE SLOTS (input_manager derivation, Python mirror)")
    print("-" * 78)
    ok = True
    ordinals = avs_ordinals(d)
    for p in arks:
        pe = pefile.PE(str(p))
        image = pe.get_memory_mapped_image()
        exports = {e.name.decode(): e.address for e in pe.DIRECTORY_ENTRY_EXPORT.symbols if e.name}
        missing = [n for n in USED_EXPORTS if n not in exports]
        slots = derive_slots(image, exports)
        name = p.stem.replace("arkmdxbio2", "").lstrip("_") or p.parent.name
        if missing or slots is None:
            ok = False
            print(f"  {name:<10} FAIL  missing exports={missing}  slots={slots}")
            continue
        verified = slots == VERIFIED
        print(f"  {name:<10} OK    10-key +{slots[0]:#x}  panels +{slots[1]:#x}..+{slots[4]:#x}  "
              f"field-map verified={verified}" + ("" if verified else "  (panels+pinpad only, no menu/card injection)"))
        op = derive_operator(pe, image, exports)
        if op is None:
            status = "FAIL" if verified else "n/a "
            ok = ok and not verified
            print(f"  {'':<10} {status}  operator fields: not derived"
                  + ("" if verified else "  (no IO-dispatcher seam on this layout -- coin / service / TEST rows hidden)"))
        else:
            c, sv, t = op["slots"]
            if verified and op["test_level"] is None:
                ok = False
                print(f"  {'':<10} FAIL  operator: TEST level not derived")
            print(f"  {'':<10} {'OK  ' if verified else 'n/a '}  operator: coin +{op['coin']:#x} (slot +{c:#x}), "
                  f"service +{op['service']:#x} (+{sv:#x}), TEST +{op['test']:#x} (+{t:#x}), "
                  f"TEST level {'+%#x' % op['test_level'] if op['test_level'] is not None else 'n/a'}, "
                  f"coin counter +{op['counter']:#x}" + ("" if verified else "  (not used: no IO-dispatcher seam)"))
        tm, why = derive_test_menu(image)
        vt = rtti_vtable(pe, image, b".?AVArkTestModeInstance@@")
        fam = property_imports(pe, ordinals) if ordinals else "n/a (no libavs-win64.dll alongside)"
        if tm is None or vt is None or fam is None:
            ok = False
            print(f"  {'':<10} FAIL  test menu: anchors={why or 'ok'} vtable={vt} property imports={fam}")
        else:
            print(f"  {'':<10} OK    test menu: instance global +{tm['global']:#x} - {tm['callbacks']:#x}, "
                  f"node +{tm['node']:#x}, vtable +{vt:#x}, property exports {fam}")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
