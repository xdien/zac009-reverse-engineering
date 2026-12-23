#!/usr/bin/env python3
"""Find all template-like EQ record regions in flash (14 00 58 02 34 00 ...) and cluster them."""
from pathlib import Path

ROOT = Path(__file__).resolve().parent
fw = (ROOT / 'input/flash_64k.bin').read_bytes()
BASE = 0x08000000

pat = b'\x14\x00\x58\x02\x34\x00\x00\x00'
locs = []
i = 0
while True:
    j = fw.find(pat, i)
    if j < 0:
        break
    locs.append(BASE + j)
    i = j + 1
print('occurrences of template EQ r00:', len(locs))
# cluster consecutive within 0x300
clusters = []
for a in locs:
    if clusters and a - clusters[-1][-1] <= 0x200:
        clusters[-1].append(a)
    else:
        clusters.append([a])
for c in clusters:
    print(f'  cluster start {c[0]:08x} .. {c[-1]:08x}  count={len(c)}  span={c[-1]-c[0]:#x}')

# For each cluster start, figure out which template block start: EQ r00 is at block start + 0
# count the blocks by checking r00 at stride 0x128 or 0x120
for c in clusters:
    start = c[0]
    for stride in (0x128, 0x120):
        n = 0
        while start + n * stride + 8 <= BASE + len(fw) and fw[start + n*stride - BASE: start + n*stride - BASE + 8] == pat:
            n += 1
        print(f'  start {start:08x} stride {stride:#x}: {n} consecutive EQ-template blocks')
