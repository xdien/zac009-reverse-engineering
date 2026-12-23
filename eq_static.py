#!/usr/bin/env python3
"""Static checks: literals, immediate offsets, and Bank04 EQ-region accesses."""
import re
import struct
from pathlib import Path

ROOT = Path(__file__).resolve().parent
FW = (ROOT / "input/flash_64k.bin").read_bytes()
LST = ROOT / "verified-run/evidence/listing.tsv"
BASE = 0x20000DA6
BLOCK = 0x128

rows = []
for line in LST.read_text(errors="replace").splitlines():
    p = line.split("\t")
    if len(p) >= 3:
        rows.append(p)


def u32(va):
    off = va - 0x08000000
    return struct.unpack_from("<I", FW, off)[0]


# 1. Literal values used in code that equal base or nearby
print("== literal pool check for 0x20000DA6 ==")
for p in rows:
    m = re.search(r"ldr[^,]*,\[(0x[0-9a-f]+)\]", p[2])
    if m:
        va = int(m.group(1), 16)
        try:
            v = u32(va)
        except Exception:
            continue
        if v == BASE or 0x20000D00 <= v <= 0x20000E00:
            print(p[0], p[1], p[2], "literal@", hex(va), "=", hex(v))

# 2. All direct references to RAM addresses in Bank04 (0x20000DA6..0x20001E2E)
print("\n== absolute RAM refs in Bank04 range (label column / refs) ==")
lo, hi = BASE, BASE + 10 * BLOCK + 0x60  # 10 blocks + slack
seen = {}
for p in rows:
    txt = p[2] + "\t" + (p[3] if len(p) > 3 else "")
    for m in re.finditer(r"\b(2000(?:0[de][0-9a-f]{2}|1[0-9a-f]{3}))\b", txt, re.I):
        a = int(m.group(1), 16)
        if lo <= a < hi:
            seen.setdefault(p[1], []).append((p[0], p[2], hex(a)))

for fn, hits in seen.items():
    print("func", fn, "count", len(hits))
    for h in hits[:20]:
        print("  ", h)

# 3. Bracket immediate offsets 0..0x127 (candidate EQ/block offsets)
print("\n== bracket immediates #0x000..#0x127 (max 200) ==")
n = 0
for p in rows:
    ins = p[2]
    for m in re.finditer(r"\[[^\]]*#0x([0-9a-fA-F]{1,3})\b", ins):
        v = int(m.group(1), 16)
        if 0 <= v <= 0x127:
            n += 1
            if n <= 200:
                print(p[0], p[1], ins)
print("total small bracket offsets:", n)

# 4. Immediate constants of interest in immediate/instructions
print("\n== selected constant searches ==")
for pat in [r"#0x258\b", r"#0x12c\b", r"#0x1e0\b", r"#0x2d0\b", r"#0x127\b",
            r"#0x118\b", r"#0x110\b", r"#0x108\b", r"#0x100\b", r"#0xfa\b",
            r"#0xf8\b", r"#0x70\b", r"#0x34\b", r"#0x78\b", r"#0x3c\b"]:
    rx = re.compile(pat)
    hits = [p for p in rows if rx.search(p[2])]
    print(pat, len(hits))
    for p in hits[:25]:
        print("  ", p[0], p[1], p[2])
