#!/usr/bin/env python3
"""Dump bank-03 export and its records (288-byte blocks), plus compare with flash template."""
from pathlib import Path
import hashlib

ROOT = Path(__file__).resolve().parent
b3 = (ROOT / 'python-zac009/export-01/bank-03.bin').read_bytes()
print('bank-03 len', len(b3), 'sha256', hashlib.sha256(b3).hexdigest())
print('288-byte blocks:', len(b3) // 288, 'remainder', len(b3) % 288)

for i in range(len(b3) // 288):
    seg = b3[i*288:(i+1)*288]
    print(f'\n--- b3 block {i} ---')
    print('  r00..r02:', ' | '.join(seg[j*8:j*8+8].hex(' ') for j in range(3)))
    for r in (30, 31, 32, 33, 34, 35):
        print(f'  r{r:02d} @0x{r*8:02x}: {seg[r*8:r*8+8].hex(" ")}  ascii={seg[r*8:r*8+8]!r}')
