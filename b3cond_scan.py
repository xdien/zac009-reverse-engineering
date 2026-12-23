#!/usr/bin/env python3
"""List all reads of G0[0] (0x200019D8) with nearby cmp, classify comparisons."""
import re
from zaclib import *
rows = listing()
idx = {r["addr"]: i for i, r in enumerate(rows)}
print("All instructions reading 0x200019d8 (+/-2 context):")
for i, r in enumerate(rows):
    if any(ref.startswith("200019d8:") for ref in r["refs"]):
        lo = max(0, i-2); hi = min(len(rows), i+4)
        print("--- %08x %s" % (r["addr"], r["ins"]))
        for j in range(lo, hi):
            rr = rows[j]
            print("     %08x  %-40s %s" % (rr["addr"], rr["ins"], " ".join(rr["refs"])))
