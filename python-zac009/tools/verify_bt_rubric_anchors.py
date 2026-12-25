#!/usr/bin/env python3
"""Re-derive the calibration anchors of the BT auto-switch evidence rubric.

Verifies every VERIFIED_STATIC anchor in
`python-zac009/docs/bt-autoswitch-evidence-rubric.md` against the pinned
static evidence under `verified-run/`:

  * verified-run/input/flash_64k.bin
  * verified-run/evidence/listing.tsv
  * verified-run/evidence/ghidra_functions.csv
  * verified-run/evidence/decompiled/*.c

Read-only. No hardware, network, writes, or external tools. Run from anywhere:

    python3 python-zac009/tools/verify_bt_rubric_anchors.py

Exit code 0 iff the input pins and every calibration anchor match.
"""

from __future__ import annotations

import hashlib
import struct
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
FLASH = REPO / "verified-run" / "input" / "flash_64k.bin"
LISTING = REPO / "verified-run" / "evidence" / "listing.tsv"
FUNCS = REPO / "verified-run" / "evidence" / "ghidra_functions.csv"
DECOMP = REPO / "verified-run" / "evidence" / "decompiled"
FLASH_BASE = 0x08000000

PINS = {
    FLASH: "97a5085c2266c5662e2079731440930fd150f8213fad218578b5ded06b4b2386",
    LISTING: "1deaab52a0a4216a66aa8f60d0e21c4063084e680429b2758cc53d6fd53a6819",
    FUNCS: "3745a371947b1cc2b48bef0a1857261e60a16172df11ba3902f7b1a425c23297",
}
DECOMP_MANIFEST = "2b7c9395514b985e01d9f550d3324cb68cac7220f2afa76b8affe7a7d0845118"

# (address, enclosing function, exact instruction, required refs substring)
INSTR_ANCHORS = [
    ("08009cd8", "08009cd8", "push {r4,lr}", ""),
    ("08009cf6", "08009cd8", "movs r1,#0x6", ""),
    ("08009cf8", "08009cd8", "b.w 0x08007d78", "08007d78:UNCONDITIONAL_CALL"),
    ("08009c04", "08009c04", "push {r4,lr}", ""),
    ("08009c24", "08009c04", "b.w 0x08007d78", "08007d78:UNCONDITIONAL_CALL"),
    ("08009c30", "08009c30", "push {r4,r5,r6,lr}", ""),
    ("08009c82", "08009c30", "tst r0,#0x30", ""),
    ("08009c8c", "08009c30", "orr r1,r1,#0x2", ""),
    ("08009c90", "08009c30", "strb r1,[r0,#0x2]", "200019da:WRITE"),
    ("08009c96", "08009c30", "bic r1,r1,#0x2", ""),
    ("08009c9a", "08009c30", "strb r1,[r0,#0x2]", "200019da:WRITE"),
    ("080061b6", "08006198", "bl 0x08007d78", "08007d78:UNCONDITIONAL_CALL"),
    ("08007f40", "08007f20", "bl 0x08009a24", "08009a24:UNCONDITIONAL_CALL"),
    ("08009a26", "08009a24", "ldr r4,[0x08009a48]", "08009a48:READ"),
    ("08009a2a", "08009a24", "mov r0,r4", "40013800:PARAM"),
    ("08009a4e", "08009a4c", "ldr r4,[0x08009a6c]", "08009a6c:READ"),
    ("08009a52", "08009a4c", "mov r0,r4", "40004400:PARAM"),
    ("08007a4c", "08007a44", "str r1,[r0,#0x0]", "e000ed08:WRITE"),
    ("08009544", "08009508", "str r0,[r1,#0x0]", "e000ed08:WRITE 08000000:DATA"),
    ("0800c1ec", "0800c1ec", "mov.w r1,#0x5000", ""),
    ("0800c1f0", "0800c1ec", "mov.w r0,#0x8000000", "08000000:PARAM"),
    ("0800c1f4", "0800c1ec", "bl 0x08007a44", "08007a44:UNCONDITIONAL_CALL"),
]

# app vector table entries (index -> raw entry)
APP_VECTORS = {
    15: 0x08007FF1,  # SysTick -> 0x08007ff0
    22: 0x080061E1,  # EXTI0 -> 0x080061e0
    23: 0x0800628D,  # EXTI1 -> 0x0800628c
    24: 0x08006321,  # EXTI2 -> 0x08006320
    26: 0x0800638D,  # EXTI4 -> 0x0800638c
    39: 0x080063F9,  # EXTI9_5 -> 0x080063f8
    44: 0x08009559,  # TIM2 -> 0x08009558
    53: 0x08009C05,  # USART1 -> 0x08009c04
    54: 0x08009C31,  # USART2 -> 0x08009c30
    55: 0x08009CD9,  # USART3 -> 0x08009cd8
}

# boot table entries at the same indices must NOT equal the app handlers
BOOT_VECTORS = {53: 0x08002B2D, 54: 0x08002B59, 55: 0x0800013B}

# (file, line number, required substring)
DECOMP_ANCHORS = [
    ("08009cd8.c", 13, "FUN_08007d78(uVar2,6);"),
    ("08009c04.c", 13, "FUN_08007d78(uVar2,2);"),
    ("08006198.c", 13, "FUN_08007d78(*(undefined *)(iVar1 + uVar2),0);"),
    ("080087fc.c", 37, "s_AT_FASSID__080089ab"),
    ("080087fc.c", 44, "s_AT_FTCPTO_300_080089c0"),
    ("080087fc.c", 46, "s_AT_FMAXSK_1_080089d0"),
    ("080087fc.c", 48, "s_AT_RELD_08008978"),
    ("080087fc.c", 56, "s_AT_FASSID_08008990"),
    ("080087fc.c", 58, "s_AT_ENTM_0800899c"),
    ("080087fc.c", 62, "s_AT_RELD_08008978"),
]

# (flash file offset, expected ASCII prefix)
FLASH_STRINGS = [
    (0x8978, b"AT+RELD\n"),
    (0x8990, b"AT+FASSID\n"),
    (0x899C, b"AT+ENTM\n"),
    (0x89C0, b"AT+FTCPTO=300\n"),
    (0x89D0, b"AT+FMAXSK=1\n"),
]

# (flash pointer word VA, expected little-endian u32)
LITERALS = [
    (0x08007A54, 0xE000ED08),
    (0x08007A50, 0x1FFFFF80),
    (0x08009A48, 0x40013800),
    (0x08009A6C, 0x40004400),
]


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def decomp_manifest() -> tuple[str, int]:
    files = sorted(DECOMP.glob("*.c"))
    lines = []
    for f in files:
        rel = f.relative_to(REPO).as_posix()
        lines.append(f"{sha256_bytes(f.read_bytes())}  {rel}\n")
    return sha256_bytes("".join(lines).encode()), len(files)


def main() -> int:
    errors: list[str] = []
    checked = 0

    # 1. provenance pins
    for path, expected in PINS.items():
        actual = sha256_bytes(path.read_bytes())
        checked += 1
        if actual != expected:
            errors.append(f"pin {path.relative_to(REPO)} = {actual}, expected {expected}")
    manifest, nfiles = decomp_manifest()
    checked += 1
    if manifest != DECOMP_MANIFEST or nfiles != 341:
        errors.append(f"decompiled manifest = {manifest} ({nfiles} files), expected {DECOMP_MANIFEST} (341)")

    flash = FLASH.read_bytes()
    if len(flash) != 65536:
        errors.append(f"flash size {len(flash)} != 65536")

    # 2. listing parse
    rows = {}
    with LISTING.open(encoding="utf-8") as fh:
        header = fh.readline().rstrip("\n")
        if header != "address\tfunction\tinstruction\treferences":
            errors.append(f"unexpected listing header: {header!r}")
        for lineno, line in enumerate(fh, start=2):
            parts = line.rstrip("\n").split("\t")
            while len(parts) < 4:
                parts.append("")
            addr, func, instr, refs = parts[:4]
            rows[addr] = (lineno, func, instr.strip(), refs.strip())
    checked += 1
    if len(rows) != 15705:
        errors.append(f"listing data rows = {len(rows)}, expected 15705")

    # 3. instruction anchors
    for addr, func, instr, refs in INSTR_ANCHORS:
        checked += 1
        row = rows.get(addr)
        if row is None:
            errors.append(f"listing missing {addr}")
            continue
        lineno, got_func, got_instr, got_refs = row
        if got_func != func:
            errors.append(f"{addr} function {got_func} != {func}")
        if got_instr != instr:
            errors.append(f"{addr} instruction {got_instr!r} != {instr!r}")
        if refs and refs not in got_refs:
            errors.append(f"{addr} refs {got_refs!r} missing {refs!r}")

    # 4. collector callers = exactly the three tagged call sites
    caller_addrs = sorted(
        addr for addr, (_, _, _, refs) in rows.items() if "08007d78" in refs
    )
    expected_callers = ["080061b6", "08009c24", "08009cf8"]
    checked += 1
    if caller_addrs != expected_callers:
        errors.append(f"FUN_08007d78 callers = {caller_addrs}, expected {expected_callers}")

    # 5. vector tables: app at 0x5000 vs boot at 0x0
    for idx, expected in APP_VECTORS.items():
        checked += 1
        val = struct.unpack_from("<I", flash, 0x5000 + idx * 4)[0]
        if val != expected:
            errors.append(f"app vector[{idx}] = 0x{val:08x}, expected 0x{expected:08x}")
    for idx, expected in BOOT_VECTORS.items():
        checked += 1
        val = struct.unpack_from("<I", flash, idx * 4)[0]
        if val != expected:
            errors.append(f"boot vector[{idx}] = 0x{val:08x}, expected 0x{expected:08x}")
        if val == APP_VECTORS.get(idx):
            errors.append(f"boot vector[{idx}] unexpectedly equals app handler 0x{val:08x}")

    # 6. pointer literals + VTOR computation
    for va, expected in LITERALS:
        checked += 1
        off = va - FLASH_BASE
        val = struct.unpack_from("<I", flash, off)[0]
        if val != expected:
            errors.append(f"literal @0x{va:08x} = 0x{val:08x}, expected 0x{expected:08x}")
    mask = struct.unpack_from("<I", flash, 0x08007A50 - FLASH_BASE)[0]
    computed_vtor = (0x08000000 & mask) | 0x5000  # FUN_08007a44(0x08000000, 0x5000)
    checked += 1
    if computed_vtor != 0x08005000:
        errors.append(f"VTOR computation = 0x{computed_vtor:08x}, expected 0x08005000")

    # 7. flash strings
    for off, prefix in FLASH_STRINGS:
        checked += 1
        if not flash[off:off + len(prefix)] == prefix:
            errors.append(f"flash string @0x{FLASH_BASE + off:08x} != {prefix!r}")
    checked += 1
    if b"ATS2825" in flash:
        errors.append("unexpected ATS2825 literal in flash_64k.bin")

    # 8. decompiled line anchors
    for fname, lineno, needle in DECOMP_ANCHORS:
        checked += 1
        path = DECOMP / fname
        if not path.exists():
            errors.append(f"missing decompiled file {fname}")
            continue
        lines = path.read_text(encoding="utf-8", errors="replace").splitlines()
        if lineno < 1 or lineno > len(lines) or needle not in lines[lineno - 1]:
            got = lines[lineno - 1] if 0 < lineno <= len(lines) else "<out of range>"
            errors.append(f"decompiled/{fname}:{lineno} = {got!r} missing {needle!r}")

    if errors:
        print(f"FAIL: {len(errors)} anchor error(s)")
        for e in errors:
            print("  -", e)
        return 1

    print(f"OK: {checked} anchor checks verified against pinned static evidence")
    print(f"  listing.tsv          rows={len(rows)} sha256={PINS[LISTING]}")
    print(f"  flash_64k.bin        bytes={len(flash)} sha256={PINS[FLASH]}")
    print(f"  ghidra_functions.csv sha256={PINS[FUNCS]}")
    print(f"  decompiled/          files={nfiles} manifest={DECOMP_MANIFEST}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
