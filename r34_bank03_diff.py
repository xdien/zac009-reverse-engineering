#!/usr/bin/env python3
"""Compare the two Bank 03 template blocks and list diff offsets."""
from pathlib import Path
ROOT = Path(__file__).resolve().parent
fw = (ROOT / 'input/flash_64k.bin').read_bytes()
BASE = 0x08000000
a = fw[0x0800D23E - BASE: 0x0800D23E - BASE + 288]
b = fw[0x0800D11E - BASE: 0x0800D11E - BASE + 288]
d = [i for i in range(288) if a[i] != b[i]]
print('bank03 tpl block0 vs block1 diff offsets:', [hex(i) for i in d])
for i in d:
    print(f'  {i:#x}: b0={a[i]:02x} b1={b[i]:02x} (record {i//8} +{i%8})')
print('\nblock0 last 40 bytes:', a[0xF8:].hex(' '))
print('block1 last 40 bytes:', b[0xF8:].hex(' '))
print('\nblock0 EQ r00..r05:', ' | '.join(a[j*8:j*8+8].hex(' ') for j in range(6)))
print('block0 r30:', a[0xF0:0xF8].hex(' '))
