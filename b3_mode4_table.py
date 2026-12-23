#!/usr/bin/env python3
"""Compact mode02/mode04 r31-r36 table incl r33 lanes for observation correlation."""
import struct
from pathlib import Path
ROOT = Path('/home/xdien/.hermes/cache/scratch/zac009')
for name, path in [('mode02', 'python-zac009/export-01/bank-04.bin'),
                   ('mode04', 'preset-mode4/bank-04.bin')]:
    b = (ROOT / path).read_bytes()
    print('==', name)
    for i in range(10):
        base = i * 296
        r31 = b[base+0xF8:base+0x100]
        r32 = b[base+0x100:base+0x108]
        r33 = b[base+0x108:base+0x110]
        r34 = b[base+0x110:base+0x118]
        r35 = b[base+0x118:base+0x120]
        print(f'H{i+1} r31={r31.hex(" ")} r33={list(r33)} r34={struct.unpack("<4H",r34)} r35={r35.hex(" ")}')
