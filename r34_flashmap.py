#!/usr/bin/env python3
"""Locate template / data regions in flash and inspect structure around 0x0800C58E."""
import struct
from pathlib import Path

ROOT = Path(__file__).resolve().parent
fw = (ROOT / 'input/flash_64k.bin').read_bytes()
BASE = 0x08000000

# max code address from listing
last = 0
for line in open(ROOT / 'verified-run/evidence/listing.tsv'):
    p = line.split('\t')
    if len(p) > 1 and p[0]:
        try:
            last = max(last, int(p[0], 16))
        except Exception:
            pass
print('last listing addr:', hex(last), 'offset', hex(last - BASE))

# pointer tables to template blocks
print('\nPointer table 0x08008454..0x08008498:')
for a in range(0x08008454, 0x08008498, 4):
    v = struct.unpack_from('<I', fw, a - BASE)[0]
    print(f'  {a:08x}: {v:08x}')

print('\nPointer table 0x0800799c..0x080079d0:')
for a in range(0x0800799c, 0x080079d0, 4):
    v = struct.unpack_from('<I', fw, a - BASE)[0]
    print(f'  {a:08x}: {v:08x}')

# Dump 32 bytes before template start and after
print('\n0x0800C560..0x0800C5A0:')
for a in range(0x0800C560, 0x0800C5A0, 16):
    print(f'  {a:08x}:', fw[a-BASE:a-BASE+16].hex(' '))
print('\nEnd of template 0x0800D110..0x0800D160:')
for a in range(0x0800D110, 0x0800D160, 16):
    print(f'  {a:08x}:', fw[a-BASE:a-BASE+16].hex(' '))

# Check region after 0x0800D120 for other structures: find runs of non-FF bytes
print('\nFlash byte stats after 0x0800D11E (template end):')
off = 0x0800D11E - BASE
rest = fw[off:]
nz = sum(1 for b in rest if b not in (0, 0xff))
print('  bytes after template:', len(rest), 'non-00/ff:', nz)
# print first/last nonzero offsets
idxs = [i for i, b in enumerate(rest) if b not in (0, 0xff)]
if idxs:
    print('  first nonzero at', hex(0x0800D11E + idxs[0]), 'last at', hex(0x0800D11E + idxs[-1]))
