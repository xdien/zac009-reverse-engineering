#!/usr/bin/env python3
"""Offline scan of G0/G1/G2 globals (RAM, EEPROM, template, refs)."""
import re, struct
from zaclib import *

def dats_of(path):
    txt = open(path).read()
    out = []
    for d in dat_names(txt):
        out.append((d, u32(d)))
    return out

print("=== DAT_ resolutions in 08006bc4.c ===")
for d, v in dats_of("verified-run/evidence/decompiled/08006bc4.c"):
    print("  DAT_%08x -> 0x%08x" % (d, v))
print("=== DAT_ resolutions in 0800a0c0.c ===")
for d, v in dats_of("verified-run/evidence/decompiled/0800a0c0.c"):
    print("  DAT_%08x -> 0x%08x" % (d, v))
print("=== DAT_ resolutions in 0800aaa4.c ===")
for d, v in dats_of("verified-run/evidence/decompiled/0800aaa4.c"):
    print("  DAT_%08x -> 0x%08x" % (d, v))

print("\n=== all listing refs to 0x200019D8..0x20001A40 ===")
rows = listing()
for r in rows:
    for ref in r["refs"]:
        m = re.match(r"([0-9a-fA-F]{8}):", ref)
        if m:
            a = int(m.group(1), 16)
            if 0x200019D8 <= a < 0x20001A40:
                print("  %08x  %-40s %s" % (r["addr"], r["ins"], ref))

print("\n=== RAM init snapshot 0x200019D8..0x20001A30 ===")
app = open("verified-run/evidence/app_init_ram.bin", "rb").read()
boot = open("verified-run/evidence/boot_init_ram.bin", "rb").read()
off = 0x19D8
print("app :", app[off:off+0x58].hex())
print("boot:", boot[off:off+0x58].hex())

print("\n=== flash template of G0/G1/G2? search 03 00 00 00 00 00 00 00 near 0x390 defaults ===")
# search for 16-byte sequence matching default G0+G1: 04 00 00 00 00 00 00 00 3c 00 19 00 00 32 01 00
pat = bytes.fromhex("04000000000000003c00190000320100")
data = flash()
idx = 0
while True:
    i = data.find(pat, idx)
    if i < 0: break
    print("  template hit at 0x%08x" % (BASE + i))
    idx = i + 1
pat2 = bytes.fromhex("04000000000000003c00190000320100")
# also partial: 3c 00 19 00 00 32 01 00
pat3 = bytes.fromhex("3c00190000320100")
idx = 0; n = 0
while True:
    i = data.find(pat3, idx)
    if i < 0: break
    print("  G1-default-like hit at 0x%08x" % (BASE + i))
    idx = i + 1; n += 1
    if n > 10: break

print("\n=== xrefs to literal addresses used by 08006bc4 (eeprom offsets) done above ===")
