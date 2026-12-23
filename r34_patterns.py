#!/usr/bin/env python3
"""Find all occurrences of the r34/r35 shared pattern 38 00 f4 01 and related value combos."""
from pathlib import Path

ROOT = Path(__file__).resolve().parent
fw = (ROOT / 'input/flash_64k.bin').read_bytes()
BASE = 0x08000000

pats = {
    '38_00_f4_01 (56,500)': b'\x38\x00\xf4\x01',
    'a4_01_38_00 (420,56)': b'\xa4\x01\x38\x00',
    'f4_01_00_00 (500,0)': b'\xf4\x01\x00\x00',
    'a4_01_00_00 (420)': b'\xa4\x01\x00\x00',
    '38_00_00_00 (56)': b'\x38\x00\x00\x00',
    'f4_01_00_01 (500,1)': b'\xf4\x01\x00\x01',
    '20_03_38_00 (800,56)': b'\x20\x03\x38\x00',
}
for name, pat in pats.items():
    locs = []
    i = 0
    while True:
        j = fw.find(pat, i)
        if j < 0:
            break
        locs.append(BASE + j)
        i = j + 1
    print(f'\n{name}: {len(locs)} occurrences')
    for a in locs:
        print(f'  {a:08x}')
