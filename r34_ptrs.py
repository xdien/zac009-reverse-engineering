#!/usr/bin/env python3
"""Find pointers to the 0x0800D11E region in flash and listing."""
from pathlib import Path
import struct

ROOT = Path(__file__).resolve().parent
fw = (ROOT / 'input/flash_64k.bin').read_bytes()
BASE = 0x08000000

for target in (0x0800D11E, 0x0800D23E, 0x0800D35E, 0x0800D36E):
    pat = struct.pack('<I', target)
    locs = [BASE + i for i in range(len(fw) - 3) if fw[i:i+4] == pat]
    print(f'ptr to {target:08x}: {[hex(x) for x in locs]}')

print('\nlisting lines with 0800d11e / 0800d23e / 0800d35e / 0800d36e:')
for line in open(ROOT / 'verified-run/evidence/listing.tsv', encoding='utf-8', errors='replace'):
    if any(x in line.lower() for x in ('0800d11e', '0800d23e', '0800d35e', '0800d36e', '0800d11', '0800d23')):
        print(line.rstrip())
