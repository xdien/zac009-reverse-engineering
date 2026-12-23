#!/usr/bin/env python3
"""Meaningful strings in flash + numeric constants scan."""
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parent
fw = (ROOT / 'input/flash_64k.bin').read_bytes()
BASE = 0x08000000

print('=== meaningful ASCII strings (>=2 letters, run>=4) ===')
for m in re.finditer(rb'[A-Za-z][A-Za-z0-9 _\-./:]{3,}', fw):
    s = m.group().decode('ascii')
    # skip runs that are mostly single letters (random code coincidences)
    if sum(c.isalpha() for c in s) < 3:
        continue
    if not re.search(r'(?i)(delay|dist|phase|sample|48|343|audio|dsp|cust|preset|speaker|chan|front|rear|sub|mode|level|gain|eq|freq|time)', s):
        continue
    print(f'{BASE + m.start():08x}: {s!r}')

print('\n=== listing immediates of interest ===')
pat = re.compile(r'#\s*(0x[0-9a-fA-F]+|\d+)')
targets = {0xbb80: '48000', 0x157: '343', 0x158: '344', 0x154: '340', 0x30: '48',
           0x1a4: '420', 0x1f4: '500', 0x38: '56', 0x320: '800'}
for line in open(ROOT / 'verified-run/evidence/listing.tsv', encoding='utf-8', errors='replace'):
    p = line.rstrip('\n').split('\t')
    if len(p) < 3:
        continue
    for m in pat.finditer(p[2]):
        tok = m.group(1)
        v = int(tok, 16) if tok.startswith('0x') else int(tok)
        if v in targets:
            print(f'{p[0]} {p[2]:50s} -> {targets[v]}')
