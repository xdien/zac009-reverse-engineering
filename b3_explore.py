#!/usr/bin/env python3
"""Explore Bank 03 pointers / tables in flash and listing refs (offline)."""
import struct
from pathlib import Path

ROOT = Path('/home/xdien/.hermes/cache/scratch/zac009')
fw = (ROOT / 'input/flash_64k.bin').read_bytes()
BASE = 0x08000000

def u32(va):
    return struct.unpack_from('<I', fw, va - BASE)[0]

for target in (0x0800D11E, 0x0800D23E):
    pat = struct.pack('<I', target)
    offs = []
    i = 0
    while True:
        i = fw.find(pat, i)
        if i < 0:
            break
        offs.append(BASE + i)
        i += 1
    print(hex(target), 'ptrs at', [hex(x) for x in offs])

for base, n in [(0x08007900, 80), (0x08008440, 48), (0x0800A5B0, 24)]:
    print('---', hex(base))
    for j in range(n):
        va = base + 4 * j
        v = u32(va)
        if 0x08000000 <= v < 0x08010000 or 0x20000000 <= v < 0x20010000:
            print(f'  {va:#010x}: {v:#010x}')

# find all RAM addresses 0x200008xx in flash data (literal pool pointers)
print('--- flash literals pointing into 0x20000800..0x20000830')
for i in range(0, len(fw) - 3, 4):
    v = struct.unpack_from('<I', fw, i)[0]
    if 0x20000800 <= v <= 0x20000830:
        print(f'  {BASE+i:#010x}: {v:#010x}')
