#!/usr/bin/env python3
"""Search flash_64k.bin strings + u16/u32 constants relevant to r34/r35."""
from pathlib import Path
import struct, re

ROOT = Path(__file__).resolve().parent
fw = (ROOT / 'input/flash_64k.bin').read_bytes()
BASE = 0x08000000

print('=== ASCII strings len>=4 containing keywords ===')
kw = ('delay', 'dist', 'phase', '48000', '48k', '343', 'sample', 'align', 'speaker',
      'channel', 'preset', 'crossover', 'sub', 'full')
for m in re.finditer(rb'[\x20-\x7e]{4,}', fw):
    s = m.group().decode('ascii', 'ignore')
    low = s.lower()
    if any(k in low for k in kw):
        print(f'0x{BASE + m.start():08x}: {s!r}')

print('\n=== u16/u32 little-endian occurrences of 0x01A4, 0x0038, 0x01F4 ===')
for pat, name in [(b'\xa4\x01', '0x01A4'), (b'\x38\x00', '0x0038'), (b'\xf4\x01', '0x01F4')]:
    locs = [BASE + i for i in range(len(fw) - 1) if fw[i:i+2] == pat]
    print(f'{name}: {len(locs)} occurrences; first 30: {[hex(x) for x in locs[:30]]}')
    if len(locs) > 30:
        print(f'  ... last 10: {[hex(x) for x in locs[-10:]]}')
