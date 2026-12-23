#!/usr/bin/env python3
"""Search ZAC-009 MCU listing/flash for r34/r35-related constants & consumers."""
import re, struct
from zaclib import *

vals = {
    56: 0x38, 500: 0x1F4, 420: 0x1A4, 800: 0x320, 48000: 0xBB80,
    343: 0x157, 344: 0x158, 10: 0xA, 360: 0x168, 1000: 0x3E8, 52: 0x34,
}
# 1) immediates in listing text (#0xNN)
print("== immediates #0x.. ==")
for v, hx in vals.items():
    pats = ["#0x%x" % hx, "#%d" % v]
    hits = []
    for r in listing():
        s = r["ins"]
        for p in pats:
            if p in s:
                hits.append((r["addr"], r["func"], s))
                break
    print("val %d (0x%x): %d hits" % (v, hx, len(hits)))
    for a, f, s in hits[:12]:
        print("    %08x %-10s %s" % (a, f, s))

# 2) literal pool u32/u16 equal values in flash (little endian) outside templates region?
print("\n== flash u16 literal occurrences (non-template) ==")
data = flash()
for v, hx in vals.items():
    if v > 0xFFFF:
        b = struct.pack("<I", v)
    else:
        b = struct.pack("<H", v)
    hits = []
    i = 0
    while True:
        j = data.find(b, i)
        if j < 0: break
        hits.append(BASE + j)
        i = j + 1
    print("val %d 0x%x: %d occurrences; first: %s" % (v, hx, len(hits), ", ".join("%08x" % x for x in hits[:15])))

# 3) strings related
print("\n== relevant printable strings ==")
for va, s in printable_strings():
    sl = s.lower()
    if any(k in sl for k in ("delay", "phase", "dist", "comp", "limit", "att", "rel", "ratio", "thresh", "pol", "eq", "hz")):
        print("  %08x %r" % (va, s))
