#!/usr/bin/env python3
"""Inspect flash template area 0x0800C58E..0x0800D480 and compare with export bank-03."""
from pathlib import Path
import hashlib

ROOT = Path(__file__).resolve().parent
fw = (ROOT / 'input/flash_64k.bin').read_bytes()
BASE = 0x08000000
b3 = (ROOT / 'python-zac009/export-01/bank-03.bin').read_bytes()
b4 = (ROOT / 'python-zac009/export-01/bank-04.bin').read_bytes()
allb = (ROOT / 'python-zac009/export-01/all-banks.bin').read_bytes()

print('bank-03 len', len(b3), 'sha', hashlib.sha256(b3).hexdigest()[:16])
print('bank-04 len', len(b4), 'sha', hashlib.sha256(b4).hexdigest()[:16])
print('all-banks len', len(allb), 'starts with b3?', allb[:len(b3)] == b3, 'then b4?', allb[len(b3):] == b4)

# find bank-03 prefix chunks in flash
needle = b3[:32]
pos = []
i = 0
while True:
    j = fw.find(needle, i)
    if j < 0:
        break
    pos.append(BASE + j)
    i = j + 1
print('b3[:32] found at:', [hex(x) for x in pos])

# find long runs of b3 bytes in flash (longest common substring via simple approach: find first 16-byte anchor)
for anchor_off in range(0, len(b3), 16):
    a16 = b3[anchor_off:anchor_off+16]
    j = fw.find(a16)
    if j >= 0:
        print(f'  b3[{anchor_off:#x}:+16] found in flash at {BASE+j:#x}')
        break

# Try parse area 0x0800D11E as blocks of 296
print('\nParse from 0x0800D11E as 296-byte blocks:')
for blk in range(4):
    start = 0x0800D11E + blk * 296
    if start + 296 > BASE + len(fw):
        break
    seg = fw[start - BASE: start - BASE + 296]
    r34 = seg[0x110:0x118]
    r35 = seg[0x118:0x120]
    r31 = seg[0xF8:0x100]
    r32 = seg[0x100:0x108]
    r33 = seg[0x108:0x110]
    r00 = seg[0:8]
    print(f'  blk{blk} @{start:08x}: r00={r00.hex(" ")} r31={r31.hex(" ")} r32={r32.hex(" ")} r33={r33.hex(" ")} r34={r34.hex(" ")} r35={r35.hex(" ")}')

# also try 288-byte blocks
print('\nParse from 0x0800D11E as 288-byte blocks:')
for blk in range(4):
    start = 0x0800D11E + blk * 288
    if start + 288 > BASE + len(fw):
        break
    seg = fw[start - BASE: start - BASE + 288]
    print(f'  blk{blk} @{start:08x}: r00={seg[0:8].hex(" ")} last16={seg[-16:].hex(" ")}')
