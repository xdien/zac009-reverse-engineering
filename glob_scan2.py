#!/usr/bin/env python3
"""Dump 50-byte blob + G0/G1/G2 templates + refs to 0x200019a6 etc."""
import re
from zaclib import *

print("flash 0x0800c51c..0x0800c58e:")
b = flash()[0x0c51c:0x0c58e]
for i in range(0, len(b), 16):
    print("  %08x: %s" % (BASE+0xc51c+i, " ".join("%02x" % x for x in b[i:i+16])))
print(" 0x0800c55c (50B):", flash()[0xc55c:0xc55c+0x32].hex())

for va in [0x200019a6, 0x200019d8, 0x200019e0, 0x200019e8, 0x200019f0]:
    rows = [r for r in listing() if any(ref.startswith("%08x:" % va) for ref in r["refs"])]
    print("\nrefs to %08x: %d" % (va, len(rows)))
    for r in rows[:25]:
        print("   %08x %-40s %s" % (r["addr"], r["ins"], " ".join(r["refs"])))

# list literals in 08006bc4..08006f70 (restore fn data)
print("\nliterals used in restore fn 08006bc4:")
for a, v in sorted(literals_for(0x08006bc4).items()):
    print("   0x%08x -> 0x%08x" % (a, v))
