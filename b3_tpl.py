#!/usr/bin/env python3
"""Inspect init RAM dumps and template pointers for Bank 03 (offline)."""
import struct
from pathlib import Path

ROOT = Path('/home/xdien/.hermes/cache/scratch/zac009')
fw = (ROOT / 'input/flash_64k.bin').read_bytes()
BASE = 0x08000000

print('literals 0x08008430..0x08008458:')
for va in range(0x08008430, 0x08008458, 4):
    v = struct.unpack_from('<I', fw, va - BASE)[0]
    print(f'  {va:#010x}: {v:#010x}')

print('\ntemplate blocks around 0x0800D11E / 0x0800D23E:')
for va in (0x0800D11E, 0x0800D23E):
    off = va - BASE
    print(f' {va:#010x}:', fw[off:off+32].hex(' '))

# hypothesis: 5 blocks at 0x0800D11E + i*0x120? or D23E?
for i in range(6):
    va = 0x0800D11E + i * 0x120
    off = va - BASE
    b = fw[off:off+288]
    print(f'blk? {i} @{va:#010x}: first8={b[:8].hex(" ")} r31={b[0xF8:0x100].hex(" ")} r32={b[0x100:0x108].hex(" ")}')

for i in range(6):
    va = 0x0800D23E + i * 0x120
    off = va - BASE
    b = fw[off:off+288]
    print(f'D23E+{i} @{va:#010x}: first8={b[:8].hex(" ")} r31={b[0xF8:0x100].hex(" ")} r32={b[0x100:0x108].hex(" ")}')

for name in ('verified-run/evidence/app_init_ram.bin', 'verified-run/evidence/boot_init_ram.bin'):
    b = (ROOT / name).read_bytes()
    print(f'\n{name}: size={len(b)}')
    print('  0x806:', b[0x806:0x806+32].hex(' '))
    print('  nonzero in 0x806..0xDA6:', sum(1 for x in b[0x806:0xDA6] if x))
    print('  bank04 0xda6:', b[0xDA6:0xDA6+32].hex(' '))
    print('  nonzero 0xda6..0x1522:', sum(1 for x in b[0xDA6:0xDA6+2960] if x))
    print('  anynonzero total:', sum(1 for x in b if x))
