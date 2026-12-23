#!/usr/bin/env python3
"""Scan listing for absolute references inside Bank 04 RAM and map to record/field."""
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parent
BASE = 0x20000DA6
STRIDE = 0x128
NBLK = 10
END = BASE + STRIDE * NBLK  # exclusive

hits = {}
with open(ROOT / 'verified-run/evidence/listing.tsv', encoding='utf-8', errors='replace') as f:
    for line in f:
        p = line.rstrip('\n').split('\t')
        if len(p) < 4:
            continue
        addr, fn, ins, refs = p[0], p[1], p[2], p[3]
        for m in re.finditer(r'\b(2000[0-9a-fA-F]{4})\b[:\s]*(\w+)?', refs):
            try:
                a = int(m.group(1), 16)
            except Exception:
                continue
            if BASE <= a < END:
                rel = a - BASE
                blk = rel // STRIDE
                off = rel % STRIDE
                rec = off // 8
                byte = off % 8
                hits.setdefault((rec, byte), []).append((addr, ins, hex(a), m.group(2)))

print(f'Bank04 absolute refs found, grouped by (record, byte):')
for (rec, byte) in sorted(hits):
    n = len(hits[(rec, byte)])
    print(f'  r{rec:02d} (rec {rec:#04x}) byte {byte}: {n} refs, sample={hits[(rec, byte)][:3]}')

print('\n=== Records referenced absolutely (any byte): ===')
print(sorted({rec for rec, _ in hits}))

# Also: any instruction text containing displacement 0x110..0x11f (raw scan, already done)
print('\n=== All listing instructions mentioning 0x110..0x11f anywhere in refs/ins ===')
for line in open(ROOT / 'verified-run/evidence/listing.tsv', encoding='utf-8', errors='replace'):
    p = line.rstrip('\n').split('\t')
    if len(p) >= 3 and re.search(r'\b(0x)?11[0-9a-f]\b', p[2]):
        print(' ', p[0], p[2])
