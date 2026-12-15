# Operator and session utilities (Step 25) — code-assist record

Status: Complete (uncommitted — maintainer commits manually)

Tasks: `.agents/tasks/2026-12-14-touchscreen-native/step25/task-01..03`.

- RE (arkmdx decomp + Ghidra, arkmdxbio2 20260915): `getArkIoManager()` = `g_d4cb20`, set by
  `arkMDXInitialize` to the MdxHWIO singleton. Slots: +0x160 TEST edge (byte +0x608; MainMode
  3 → 4), +0x1C8 TEST hold (+0x617), +0x170 service edge (+0x609; ArkGameMode service count),
  +0x178 coin edge (+0x60A; gamemdx SYS_COIN), +0xD0 coin delta (`[+0x90C] − [+0x908]`;
  ArkGameMode coin total). stepUpdate (`FUN_1800ce9e0`) rewrites the edges every frame and
  sets prev = cur before cur += board delta.
- TDD: model action kind + availability (mod menu 54 → 57), utility row gates + settings key +
  decoders (touch 392 → 402).
- Validation: cargo check 0 warnings, fmt, both DLL builds clean, sweep ALL GREEN, ark leg OK.
