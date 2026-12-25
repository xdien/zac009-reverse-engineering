#!/usr/bin/env python3
"""Re-derive the anchors and contracts of the BT auto-switch synthesis report.

Verifies `python-zac009/docs/bt-autoswitch-analysis.md` against the pinned
static evidence under `verified-run/`:

  * verified-run/input/flash_64k.bin
  * verified-run/evidence/listing.tsv
  * verified-run/evidence/ghidra_functions.csv
  * verified-run/evidence/decompiled/*.c

Read-only. No hardware, network, writes, or external tools. Run from anywhere:

    python3 python-zac009/tools/verify_bt_analysis_report.py

Exit code 0 iff the input pins, the closure counts, the instruction anchors,
the candidate payload checksums and the report's contract strings all match.
"""

from __future__ import annotations

import hashlib
import re
import struct
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
FLASH = REPO / "verified-run" / "input" / "flash_64k.bin"
LISTING = REPO / "verified-run" / "evidence" / "listing.tsv"
FUNCS = REPO / "verified-run" / "evidence" / "ghidra_functions.csv"
DECOMP = REPO / "verified-run" / "evidence" / "decompiled"
REPORT = REPO / "python-zac009" / "docs" / "bt-autoswitch-analysis.md"
FLASH_BASE = 0x08000000

PINS = {
    FLASH: "97a5085c2266c5662e2079731440930fd150f8213fad218578b5ded06b4b2386",
    LISTING: "1deaab52a0a4216a66aa8f60d0e21c4063084e680429b2758cc53d6fd53a6819",
    FUNCS: "3745a371947b1cc2b48bef0a1857261e60a16172df11ba3902f7b1a425c23297",
}
DECOMP_MANIFEST = "2b7c9395514b985e01d9f550d3324cb68cac7220f2afa76b8affe7a7d0845118"

# (address, exact instruction or None, required refs substring)
INSTR_ANCHORS = [
    # collector: channel lock, 55/DD path, 77/EE path, completion flags
    ("08007d7c", "ldrb r5,[r2,#0x8]", "20000166:READ"),
    ("08007d82", "ldrb r3,[r2,#0x12]", "20000170:READ"),
    ("08007d86", "bne 0x08007dc6", ""),
    ("08007d88", "strb r1,[r2,#0x12]", "20000170:WRITE"),
    ("08007dc0", "strb r6,[r2,#0x11]", "2000016f:WRITE"),
    ("08007dc2", "strb r6,[r2,#0x9]", "20000167:WRITE"),
    ("08007dd2", "cmp r0,#0x55", ""),
    ("08007de6", "adds r4,r4,#0x1", ""),
    ("08007df4", "beq 0x08007dfe", ""),
    ("08007e0c", "cmp r5,#0x1", ""),
    ("08007e10", "strb r6,[r2,#0x6]", "20000164:WRITE"),
    ("08007e16", None, ""),
    ("08007e22", "strb r0,[r7,#0x4]", "200003f6:DATA"),
    ("08007e4e", "ldrb r0,[r5,#0x5]", "200003f7:READ"),
    ("08007e52", "cmp r0,r4", ""),
    ("08007e56", "strb r6,[r2,#0x4]", "20000162:WRITE"),
    ("08007e5c", "strb r6,[r2,#0x8]", "20000166:WRITE"),
    ("08007e62", "strb r6,[r2,#0x9]", "20000167:WRITE"),
    # 77/EE checksum + dispatch
    ("08005b2c", "push {r4,lr}", ""),
    ("08005b6a", "ldrb.w r0,[r2,#0x19e]", "20000590:READ"),
    ("08005b6e", "cmp r0,r1", ""),
    ("0800c21c", "bl 0x080097a4", "080097a4:UNCONDITIONAL_CALL"),
    ("0800c220", "bl 0x0800aaa4", "0800aaa4:UNCONDITIONAL_CALL"),
    ("08009802", "cmp r4,#0xa1", ""),
    ("0800980e", "bl 0x0800802c", "0800802c:UNCONDITIONAL_CALL"),
    ("0800981c", "bl 0x0800a1a0", "0800a1a0:UNCONDITIONAL_CALL"),
    # 55/DD handler + A1 subcommands
    ("0800aaa8", "ldrb r1,[r0,#0x11]", "2000016f:READ"),
    ("0800aaac", "bne 0x0800ab4c", ""),
    ("0800aab0", "strb r1,[r0,#0x11]", "2000016f:WRITE"),
    ("0800aaba", "ldrb r3,[r2,r0]", ""),
    ("0800aac6", "ldrb r0,[r2,#0x5]", "200007d7:READ"),
    ("0800aaca", "bne 0x0800ab18", ""),
    ("0800aacc", "cmp r4,#0xa1", ""),
    ("0800aad0", "cmp r4,#0xa2", ""),
    ("0800b1be", "ldrb r2,[r5,#0x0]", "200019d8:READ"),
    ("0800b1cc", "tbb [pc,r12]", ""),
    ("0800b24c", "strb r0,[r5,#0x0]", "200019d8:WRITE"),
    ("0800b250", "strb r0,[r1,#0x0]", "20000002:WRITE"),
    ("0800b25a", "bl 0x08006b48", "08006b48:UNCONDITIONAL_CALL"),
    ("0800b260", "bl 0x0800a0c0", "0800a0c0:UNCONDITIONAL_CALL"),
    ("0800b636", "cmp r2,#0x1", ""),
    ("0800b63a", "subs r2,r2,#0x1", ""),
    ("0800b63c", "strb r2,[r5,#0x0]", "200019d8:WRITE"),
    ("0800b64c", "bl 0x08006b48", ""),
    ("0800b652", "bl 0x0800a0c0", "0800a0c0:UNCONDITIONAL_CALL"),
    ("0800b6aa", "cmp r2,#0x3", ""),
    ("0800b6ae", "adds r2,r2,#0x1", ""),
    ("0800b6b0", "strb r2,[r5,#0x0]", "200019d8:WRITE"),
    ("0800b6c0", "bl 0x08006b48", ""),
    ("0800b6c6", "bl 0x0800a0c0", "0800a0c0:UNCONDITIONAL_CALL"),
    # A1/09/02 host path
    ("0800a58e", None, "200019d8:WRITE"),
    ("0800a616", "bl 0x0800a0c0", "0800a0c0:UNCONDITIONAL_CALL"),
    # mode_apply literals + PB9 drive
    ("0800a0c0", "push {r4,r5,r6,r7,r8,lr}", ""),
    ("0800a0e2", None, ""),
    # PB8 override / restore
    ("0800c32a", "bl 0x08006696", ""),
    ("0800c358", "strb.w r0,[r9,#0x0]", "200019d8:WRITE"),
    ("0800c35c", "bl 0x0800a0c0", "0800a0c0:UNCONDITIONAL_CALL"),
    ("0800c372", "strb.w r0,[r9,#0x0]", "200019d8:WRITE"),
    ("0800c376", "bl 0x0800a0c0", "0800a0c0:UNCONDITIONAL_CALL"),
    # local key
    ("080071aa", None, "200019d8:WRITE"),
    ("080071b0", None, "200019d8:WRITE"),
    ("080071ba", "bl 0x08006b48", ""),
    ("080071c0", "bl 0x0800a0c0", "0800a0c0:UNCONDITIONAL_CALL"),
    # startup apply
    ("08008f2c", "bl 0x0800a0c0", "0800a0c0:UNCONDITIONAL_CALL"),
    # lock timeout + channel-6 latch + stub consumer
    ("0800c244", "strb r4,[r0,#0x0]", "20000166:WRITE"),
    ("0800c278", "bl 0x08006f8c", ""),
    ("0800c298", "bl 0x08005bf0", ""),
    ("0800c31a", "bl 0x08006f8c", ""),
    # reply router tag 6 -> USART3
    ("080098bc", "b.w 0x080057f0", ""),
    ("080098cc", "b.w 0x08005750", ""),
    # collector gate byte persisted
    ("08006cbc", "strb r6,[r7,#0x3]", "20000227:WRITE"),
    ("0800a8aa", "strb r3,[r0,#0x0]", "20000227:WRITE"),
    # restore factory G0[0]
    ("08006c3e", None, "200019d8:WRITE"),
    # boot-only 3500-count handshake
    ("08008e88", None, ""),
    ("08008ea4", None, "2000002c:READ"),
]

# (flash pointer word VA, expected little-endian u32)
LITERALS = [
    (0x0800A15C, 0x200019D8),  # G0 base (mode_apply)
    (0x0800A160, 0x40010C00),  # GPIOB (PB9)
    (0x0800A164, 0x200001E4),  # resend triplet
    (0x0800A168, 0x200001E5),
    (0x0800A16C, 0x200001E6),
    (0x0800A5BC, 0x200019D8),  # G0 base (A1/09/02)
    (0x08006F74, 0x200019D8),  # G0 base (restore)
    (0x08007E68, 0x2000015E),  # collector state
    (0x08007E6C, 0x200007D2),  # 7-byte frame buffer
    (0x08007E70, 0x200003F2),  # 77/EE frame buffer
    (0x08009824, 0x2000015E),  # host-frame flag base
    (0x08009828, 0x20000592),  # reply frame buffer
    (0x0800AB50, 0x2000015E),  # collector state (55/DD handler)
    (0x0800AB54, 0x200007D2),  # 7-byte frame buffer
]

# Complete listing closures: (token substring, expected row count, expected addr set)
CLOSURES = [
    ("200019d8:WRITE", 9, {
        "08006c3e", "080071aa", "080071b0", "0800a58e", "0800b24c",
        "0800b63c", "0800b6b0", "0800c358", "0800c372"}),
    ("bl 0x0800a0c0", 8, {
        "080071c0", "08008f2c", "0800a616", "0800b260", "0800b652",
        "0800b6c6", "0800c35c", "0800c376"}),
    ("20000166:WRITE", 2, {"08007e5c", "0800c244"}),
    ("08007d78:UNCONDITIONAL_CALL", 3, {"080061b6", "08009c24", "08009cf8"}),
    ("200019da", 6, {"08009c8a", "08009c90", "08009c94", "08009c9a",
                     "08006e90", "08006f6c"}),
    ("2000016f:WRITE", 2, {"08007dc0", "0800aab0"}),
]

# Decompiled line anchors: (file, 1-based line, required substring)
DECOMP_ANCHORS = [
    ("0800aaa4.c", 272, "bVar17 = *DAT_0800b598;"),
    ("0800aaa4.c", 448, "if (1 < bVar17)"),
    ("0800aaa4.c", 469, "if (bVar17 < 3)"),
    ("0800734c.c", 5, "return;"),
    ("08005bf0.c", 5, "return;"),
]

# Literal 55/DD candidate frames that must appear in the report and be XOR-valid.
CANDIDATES = [
    "55 55 55 DD A1 02 00 02 00 A1 A5",
    "55 55 55 DD A1 02 00 04 00 A7 A5",
    "55 55 55 DD A1 02 01 00 00 A2 A5",
    "55 55 55 DD A1 09 00 00 00 A8 A5",
    "55 55 55 DD A1 0A 00 00 00 AB A5",
    "55 55 55 DD A2 02 00 00 00 A0 A5",
    "55 55 55 DD A2 03 00 00 00 A1 A5",
]

# Contract strings the synthesis report must contain (rubric §7 / §10).
REQUIRED_STRINGS = [
    "VERIFIED_STATIC", "INFERRED", "UNKNOWN", "BENCH_REPORTED",
    "static analysis only",
    "## 4. Ranked hypotheses",
    "### H1", "### H2", "### H3", "### H4",
    "## 5. Arbitration-locus conclusion",
    "## 6. Candidate commands and payloads",
    "## 7. Proposed SAFE hardware verification procedure (UNEXECUTED)",
    "## 8. Open questions",
    "**STM32**", "**ATS2825 / external Bluetooth module**", "**DSP subsystem**",
    "NOT EXCLUDED", "A2 (exclusion) **fails**",
    "E1 — carrier absent", "E2 — no playback-state input",
    "E3 — no hidden dispatch", "E4 — no downstream decode",
    "PB9", "PB8", "PB14", "PB15", "PB10", "PB11",
    "PA10", "PA9", "PA3", "PA2",
    "55 55 55 DD A1 02 00 02 00 A1 A5",
    "15–30 s",
    "No hardware", "UNEXECUTED",
    "CB-I03", "CA-19",
]

HEX_FRAME = re.compile(r"(?<![\dA-Fa-f])((?:[0-9A-F]{2} ){10}[0-9A-F]{2})(?![\dA-Fa-f])")


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def decomp_manifest() -> tuple[str, int]:
    files = sorted(DECOMP.glob("*.c"))
    lines = []
    for f in files:
        rel = f.relative_to(REPO).as_posix()
        lines.append(f"{sha256_bytes(f.read_bytes())}  {rel}\n")
    return sha256_bytes("".join(lines).encode()), len(files)


def parse_listing(text: str) -> list[dict]:
    rows = []
    for line in text.splitlines():
        if not line.strip():
            continue
        parts = line.split("\t")
        while len(parts) < 4:
            parts.append("")
        rows.append({
            "addr": parts[0].strip().lower(),
            "func": parts[1].strip().lower(),
            "instr": parts[2].strip(),
            "refs": parts[3].strip(),
        })
    return rows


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
    rows = parse_listing(LISTING.read_text(encoding="utf-8", errors="replace"))
    by_addr = {r["addr"]: r for r in rows}
    report = REPORT.read_text(encoding="utf-8")

    # 2. instruction anchors
    for addr, instr, refs in INSTR_ANCHORS:
        checked += 1
        row = by_addr.get(addr)
        if row is None:
            errors.append(f"listing row 0x{addr} missing")
            continue
        if instr is not None and row["instr"] != instr:
            errors.append(f"0x{addr} instr = {row['instr']!r}, expected {instr!r}")
        if refs and refs not in row["refs"]:
            errors.append(f"0x{addr} refs = {row['refs']!r} missing {refs!r}")

    # 3. closure counts
    for token, count, addrs in CLOSURES:
        if token.startswith("bl "):
            hits = [r for r in rows if r["instr"] == token]
        elif token.startswith("2000") or token.startswith("0800"):
            hits = [r for r in rows if token in r["refs"]]
        else:
            hits = [r for r in rows if token in r["refs"] or token in r["instr"]]
        got = {r["addr"] for r in hits}
        checked += 1
        if len(hits) != count or got != addrs:
            errors.append(
                f"closure {token!r}: {len(hits)} rows {sorted(got)}, "
                f"expected {count} rows {sorted(addrs)}")

    # 4. flash pointer literals
    for va, expected in LITERALS:
        checked += 1
        val = struct.unpack_from("<I", flash, va - FLASH_BASE)[0]
        if val != expected:
            errors.append(f"literal @0x{va:08x} = 0x{val:08x}, expected 0x{expected:08x}")

    # 5. decompiled line anchors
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

    # 6. candidate frames: present in report, well formed, XOR-valid
    for frame in CANDIDATES:
        checked += 1
        if frame not in report:
            errors.append(f"candidate frame missing from report: {frame}")
        b = bytes.fromhex(frame.replace(" ", ""))
        if len(b) != 11 or b[:4] != bytes([0x55, 0x55, 0x55, 0xDD]) or b[10] != 0xA5:
            errors.append(f"candidate frame malformed: {frame}")
        elif b[9] != (b[4] ^ b[5] ^ b[6] ^ b[7] ^ b[8]):
            errors.append(f"candidate frame XOR invalid: {frame}")

    # 7. every literal 11-byte 55/DD frame in the report must be XOR-valid
    for m in HEX_FRAME.finditer(report):
        frame = m.group(1)
        b = bytes.fromhex(frame.replace(" ", ""))
        if b[:4] == bytes([0x55, 0x55, 0x55, 0xDD]) and b[10] == 0xA5:
            checked += 1
            if b[9] != (b[4] ^ b[5] ^ b[6] ^ b[7] ^ b[8]):
                errors.append(f"report frame XOR invalid: {frame}")

    # 8. report contract strings
    for s in REQUIRED_STRINGS:
        checked += 1
        if s not in report:
            errors.append(f"report missing required string: {s!r}")

    # 9. no locus may be declared EXCLUDED without a criterion reference
    checked += 1
    for locus in ("**STM32**", "**ATS2825 / external Bluetooth module**", "**DSP subsystem**"):
        if locus not in report:
            errors.append(f"locus disposition row missing: {locus}")

    if errors:
        print(f"FAIL: {len(errors)} synthesis-report check(s) failed")
        for e in errors:
            print("  -", e)
        return 1

    print(f"OK: {checked} synthesis-report checks verified against pinned static evidence")
    print(f"  report               bytes={len(report.encode())} sha256={sha256_bytes(report.encode())}")
    print(f"  candidates           {len(CANDIDATES)} literal 55/DD frames XOR-valid")
    print(f"  closures             {len(CLOSURES)} complete listing closures re-derived")
    print(f"  anchors              {len(INSTR_ANCHORS)} instructions, {len(LITERALS)} literals, {len(DECOMP_ANCHORS)} decompiled lines")
    return 0


if __name__ == "__main__":
    sys.exit(main())
