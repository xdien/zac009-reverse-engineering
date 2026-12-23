#!/usr/bin/env python3
"""Collect DCP680 disasm refs to the per-channel 288-byte block tail (0x81d420..0x81d460)."""
import re
lines = open('/home/xdien/zac-chs-re-ghidra/out/full_disasm.txt', errors='ignore')
pat = re.compile(r'(81d4[2-6][0-9a-f])', re.I)
hits = {}
for ln in lines:
    m = pat.search(ln)
    if m:
        addr = m.group(1).lower()
        hits.setdefault(addr, []).append(ln.rstrip())
for k in sorted(hits):
    print("=== 0x%s (%d)" % (k, len(hits[k])))
    for ln in hits[k][:12]:
        print("  ", ln[:160])
