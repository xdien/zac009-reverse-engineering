#!/usr/bin/env python3
"""Check app scatter source vs init RAM for Bank03/scratch regions."""
import struct
from pathlib import Path
ROOT = Path('/home/xdien/.hermes/cache/scratch/zac009')
fw = (ROOT / 'input/flash_64k.bin').read_bytes()
BASE = 0x08000000
src = 0x0800D470
size = 6992
blob = fw[src - BASE: src - BASE + size]
print('scatter src 0x0800D470 size', size, 'first32', blob[:32].hex(' '))
for ram in (0x20000806, 0x20000DA6, 0x20001936, 0x20001A30, 0x20001E0F):
    off = ram - 0x200002C0
    print(f'RAM {ram:#x} blob off {off:#x}:',
          blob[off:off+32].hex(' ') if 0 <= off < size else 'OUTSIDE')
print('nonzero blob', sum(1 for x in blob if x))
# regions of nonzero in blob
runs = []
inrun = False
for i, x in enumerate(blob):
    if x and not inrun:
        st = i; inrun = True
    if inrun and (not x or i == len(blob)-1):
        runs.append((st, i)); inrun = False
print('nonzero runs (first 30):', [(hex(0x200002C0+a), hex(0x200002C0+b)) for a, b in runs[:30]])
print('total runs', len(runs))
# ram init file offsets around 0x1A00..0x1E10 and 0x800..0xDA6
for name in ('verified-run/evidence/app_init_ram.bin','verified-run/evidence/boot_init_ram.bin'):
    b=(ROOT/name).read_bytes()
    print(name, 'at 0x1a30:', b[0x1a30:0x1a50].hex(' '), 'nonzero 0x1a00..0x1e10:', sum(1 for x in b[0x1a00:0x1e10] if x))
    print('  at 0x1936:', b[0x1936:0x1946].hex(' '))
