#!/usr/bin/env python3
"""Scan firmware listing for any fixed access/constant tied to r34/r35 (0x110..0x11F).

Bank 04 block stride 0x128; r34 at +0x110, r35 at +0x118.
A fixed-offset access to block i r34/r35 would use a displacement
0x110 + i*0x128 .. 0x11F + i*0x128 (or an absolute RAM address).
"""
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parent
rows = []
for line in open(ROOT / 'verified-run/evidence/listing.tsv', encoding='utf-8', errors='replace'):
    p = line.rstrip('\n').split('\t')
    if len(p) >= 4:
        rows.append(p)

# displacement -> (block, record, byte) for every byte of r34/r35 in blocks 0..9
disp = {}
for i in range(10):
    for k in range(8):
        disp[0x110 + i * 0x128 + k] = (i, 34, k)
        disp[0x118 + i * 0x128 + k] = (i, 35, k)

print('=== 1. Immediates equal to any r34/r35 block displacement (0x110..0x11F + i*0x128) ===')
hits = 0
for p in rows:
    ins = p[2]
    for m in re.finditer(r'#\s*(0x[0-9a-fA-F]+)', ins):
        v = int(m.group(1), 16)
        if v in disp:
            i, rec, k = disp[v]
            hits += 1
            print(f'  {p[0]} {ins:44s} disp={v:#x} -> block{i} r{rec}+{k}')
print('total:', hits)

print('\n=== 2. Any bracket displacement 0x110..0x11F ===')
for p in rows:
    if re.search(r'\[[^\]]*#0x11[0-9a-fA-F]\]', p[2]):
        print(f'  {p[0]} {p[2]}')

print('\n=== 3. Any literal #0x110..0x11F anywhere ===')
for p in rows:
    if re.search(r'#0x11[0-9a-fA-F]\b', p[2]):
        print(f'  {p[0]} {p[2]}')

print('\n=== 4. Constants 0x1A4 (420), 0x1F4 (500), 0x38 (56), 0x500 as instruction immediate ===')
for val, name in (('0x1a4', '420'), ('0x1f4', '500'), ('0x38', '56'), ('0x500', '1280')):
    print(f'-- {val} ({name}) --')
    for p in rows:
        if re.search(rf'#\s*{val}\b', p[2].lower()):
            print(f'  {p[0]} {p[2]}')

print('\n=== 5. Absolute RAM references inside Bank04 (0x20000DA6..0x20001935) ===')
BASE = 0x20000DA6
END = BASE + 10 * 0x128
seen = {}
for p in rows:
    for m in re.finditer(r'\b(2000[0-9a-fA-F]{4})\b', p[3]):
        a = int(m.group(1), 16)
        if BASE <= a < END:
            rel = a - BASE
            key = (rel // 0x128, (rel % 0x128) // 8)
            seen.setdefault(key, []).append((p[0], hex(a)))
for (blk, rec), v in sorted(seen.items()):
    print(f'  block{blk} record{rec}: {len(v)} refs, e.g. {v[:3]}')
