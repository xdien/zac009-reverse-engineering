#!/usr/bin/env python3
"""List non-stack small-offset memory operations in Bank04-related functions."""
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parent
LST = ROOT / "verified-run/evidence/listing.tsv"
FUNCS = {"080073f8", "0800802c", "080098ec", "0800a1a0", "0800aaa4", "080089e0", "08008e94", "08007370"}
rows = []
for line in LST.read_text(errors="replace").splitlines():
    p = line.split("\t")
    if len(p) >= 3:
        rows.append(p)

hits = []
for p in rows:
    fn = p[1].lower()
    if fn not in FUNCS:
        continue
    ins = p[2]
    if "sp" in ins.split("[")[-1] if "[" in ins else False:
        # crude: skip [sp,...]
        if re.search(r"\[[^\]]*sp[^\]]*\]", ins):
            continue
    for m in re.finditer(r"\[[^\]]*#0x([0-9a-fA-F]{1,3})\b", ins):
        v = int(m.group(1), 16)
        if v <= 0x12f:
            hits.append((p[0], fn, ins, hex(v)))
print("non-sp small bracket offsets in target funcs:", len(hits))
for h in hits:
    print(*h)

# Explicit search for record/field offset math: '#0x8' near base in A1 handler etc already.
# Check all instructions in A1/A2 handlers that load base 0x20000da6 and nearby lines?
print("\nAll instructions in 0800aaa4 mentioning 0x18, 0x1f, 0x20, 0x24, 0x0..0xf0 as immediate:")
for p in rows:
    if p[1].lower() != "0800aaa4":
        continue
    if re.search(r"#0x(?:[0-9a-f]{1,2})\b", p[2]):
        print(p[0], p[2])
