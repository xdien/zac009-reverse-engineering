#!/usr/bin/env python3
"""Dump USART1 (panel) A1/A2 handler instructions and TBB tables."""
import re, struct, sys
from zaclib import *

def dump_range(start, end, resolve=True):
    rows = range_ins(start, end)
    for r in rows:
        extra = ""
        if resolve and r["refs"]:
            extra = "  ; " + " ".join(r["refs"])
            for ref in r["refs"]:
                m = re.match(r"([0-9a-fA-F]{8}):(READ|WRITE)", ref)
                if m and r["ins"].startswith("ldr") and "[0x" in r["ins"]:
                    a = int(m.group(1), 16)
                    if 0x08000000 <= a < 0x0800f000:
                        extra += " => 0x%08X" % u32(a)
        print("%08x  %-46s%s" % (r["addr"], r["ins"], extra))

def main():
    what = sys.argv[1] if len(sys.argv) > 1 else "tbb"
    if what == "tbb":
        for label, a, b in [("A2 0800AE0A", 0x0800AE0A, 0x0800AE50),
                            ("A1 0800B1CC", 0x0800B1CC, 0x0800B210),
                            ("entry 0800AAA4", 0x0800AAA4, 0x0800ABE0)]:
            print("==== %s ====" % label)
            dump_range(a, b)
    elif what == "full":
        a = int(sys.argv[2], 16); b = int(sys.argv[3], 16)
        dump_range(a, b)
    elif what == "lits":
        for a in sorted(literals_for(0x0800AAA4)):
            print("0x%08x -> 0x%08x" % (a, u32(a)))
    elif what == "dats":
        import io
        txt = open("verified-run/evidence/decompiled/0800aaa4.c").read()
        for d in dat_names(txt):
            print("DAT_%08x -> 0x%08x" % (d, u32(d)))

main()
