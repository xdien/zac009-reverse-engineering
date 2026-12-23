#!/usr/bin/env python3
"""Strings in flash + numeric constant scan in listing for delay/fs related values."""
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parent
fw = (ROOT / 'input/flash_64k.bin').read_bytes()
BASE = 0x08000000

print('=== all ASCII runs >=4 in flash (offset, ascii) ===')
for m in re.finditer(rb'[\x20-\x7e]{4,}', fw):
    a = BASE + m.start()
    print(f'{a:08x}: {m.group().decode("ascii")!r}')

print('\n=== listing immediates of interest ===')
targets = {
    0xbb80: '48000', 0x157: '343', 0x158: '344', 0x154: '340',
    0x30: '48', 0x157c: '5500', 0x151: '337', 0x2a: '42',
    0x2710: '10000', 0x3e8: '1000', 0x258: '600',
    0x1a4: '420', 0x1f4: '500', 0x38: '56', 0x320: '800',
    0x29: '41', 0x43: '67',
}
pat = re.compile(r'#\s*(0x[0-9a-fA-F]+|\d+)')
for line in open(ROOT / 'verified-run/evidence/listing.tsv', encoding='utf-8', errors='replace'):
    p = line.rstrip('\n').split('\t')
    if len(p) < 3:
        continue
    for m in pat.finditer(p[2]):
        tok = m.group(1)
        v = int(tok, 16) if tok.startswith('0x') else int(tok)
        if v in (0xbb80, 0x157, 0x158, 0x154, 0x30, 0x1a4, 0x1f4, 0x38, 0x320):
            print(f'{p[0]} {p[2]:50s} -> {targets.get(v, v)}')
