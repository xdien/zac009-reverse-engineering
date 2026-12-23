#!/usr/bin/env python3
"""Decode TBB tables and dump handler ranges to files."""
import re, struct
from zaclib import *

def tbb_table(addr, n):
    pc = addr + 4
    out = []
    for i in range(n):
        b = u8(pc + i)
        out.append((i, pc + b * 2))
    return out

def fmt(rows, out):
    for r in rows:
        extra = ""
        for ref in r["refs"]:
            m = re.match(r"([0-9a-fA-F]{8}):(READ|WRITE)", ref)
            if m and r["ins"].startswith("ldr") and "[0x" in r["ins"]:
                a = int(m.group(1), 16)
                if 0x08000000 <= a < 0x0800f000:
                    try:
                        extra += " =>0x%08X(%d)" % (u32(a), u32(a))
                    except Exception:
                        pass
        out.write("%08x  %-44s %s %s\n" % (r["addr"], r["ins"], " ".join(r["refs"]), extra))

print("== A2 TBB at 0800ae0a (pc=0800ae0e) ==")
for i, t in tbb_table(0x0800ae0a, 12):
    print("idx 0x%02x -> 0x%08x" % (i, t))
print("== A1 TBB at 0800b1cc (pc=0800b1d0) ==")
for i, t in tbb_table(0x0800b1cc, 36):
    print("idx 0x%02x -> 0x%08x" % (i, t))

with open("u1_a2_handler.txt", "w") as f:
    fmt(range_ins(0x0800adf8, 0x0800b194), f)
with open("u1_a1_handler.txt", "w") as f:
    fmt(range_ins(0x0800b194, 0x0800b5d0), f)
print("wrote u1_a2_handler.txt u1_a1_handler.txt")
