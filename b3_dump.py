#!/usr/bin/env python3
"""Dump Bank03 template (5 blocks), parse 36 records, compare with Bank04."""
import hashlib
import struct
from pathlib import Path

ROOT = Path('/home/xdien/.hermes/cache/scratch/zac009')
fw = (ROOT / 'input/flash_64k.bin').read_bytes()
BASE = 0x08000000

def flash_slice(va, n):
    return fw[va - BASE: va - BASE + n]

D_BLK0 = 0x0800D23E
D_BLK14 = 0x0800D11E
blocks = []
for i in range(5):
    va = D_BLK0 if i == 0 else D_BLK14
    blocks.append(flash_slice(va, 288))

print('== template VA / sha256 ==')
for i, b in enumerate(blocks):
    print(f'block {i}: 0x{D_BLK0 if i==0 else D_BLK14:08X} sha256={hashlib.sha256(b).hexdigest()[:16]}')

print('\n== all-5-block diff ==')
for i in range(1, 5):
    d = [j for j in range(288) if blocks[i][j] != blocks[0][j]]
    print(f'block{i} vs block0: {len(d)} diff bytes, offsets={[hex(x) for x in d]}; vs block1:',
          [hex(x) for x in range(288) if blocks[i][x] != blocks[1][x]])

print('\n== records (8 bytes each) block0 | block1..4 ==')
for r in range(36):
    b0 = blocks[0][r*8:(r+1)*8]
    b1 = blocks[1][r*8:(r+1)*8]
    u0 = struct.unpack('<4H', b0)
    u1 = struct.unpack('<4H', b1)
    same = '' if b0 == b1 else ' DIFF'
    print(f'r{r:02d} off=0x{r*8:03X} b0={b0.hex(" ")} {u0} | b1={b1.hex(" ")} {u1}{same}')

print('\n== compare Bank03 block0 vs Bank04 template block0 (0x0800C58E) ==')
t4_0 = flash_slice(0x0800C58E, 296)
for r in range(36):
    a = blocks[0][r*8:(r+1)*8]
    b = t4_0[r*8:(r+1)*8]
    if a != b:
        print(f'r{r:02d} B03={a.hex(" ")} B04={b.hex(" ")}')
print('B04 r36:', t4_0[0x120:0x128].hex(' '))
print('B03 block0 last 4 (=r35):', blocks[0][0x118:0x120].hex(' '), 'B04 r35:', t4_0[0x118:0x120].hex(' '))
print('B04 template records r31..r36:')
for r in range(31, 37):
    print(f'  r{r}: {t4_0[r*8:(r+1)*8].hex(" ")} u16={struct.unpack("<4H", t4_0[r*8:(r+1)*8])}')

print('\n== compare Bank04 runtime mode02/mode04 r31..r36 block0/1 ==')
b4_m2 = (ROOT / 'python-zac009/export-01/bank-04.bin').read_bytes()
b4_m4 = (ROOT / 'preset-mode4/bank-04.bin').read_bytes()
for name, b4 in [('mode02', b4_m2), ('mode04', b4_m4)]:
    print(name)
    for blk in (0, 1):
        base = blk * 296
        for r in (31, 32, 33, 34, 35, 36):
            rec = b4[base + r*8: base + r*8 + 8]
            print(f'  blk{blk} r{r}: {rec.hex(" ")} u16={struct.unpack("<4H", rec)}')

print('\n== runtime bank03 zero check ==')
rt = (ROOT / 'python-zac009/export-01/bank-03.bin').read_bytes()
print('size', len(rt), 'nonzero', sum(1 for x in rt if x), 'sha256', hashlib.sha256(rt).hexdigest())
