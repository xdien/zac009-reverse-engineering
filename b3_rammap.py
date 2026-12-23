#!/usr/bin/env python3
"""Map RAM literals around 0x20001900..0x20001B00 and check EEPROM backup."""
import re
import struct
from pathlib import Path

ROOT = Path('/home/xdien/.hermes/cache/scratch/zac009')
lines = (ROOT / 'verified-run/evidence/listing.tsv').read_text(errors='replace').splitlines()
pat = re.compile(r'2000(19[0-9a-f]{2}|1a[0-9a-f]{2}|1b[0-9a-f]{2})', re.I)
seen = {}
for ln in lines:
    if pat.search(ln):
        parts = ln.split('\t')
        if len(parts) >= 4:
            m = pat.search(ln)
            seen.setdefault(m.group(0), set()).add((parts[0], parts[2], parts[3][:80]))
for k in sorted(seen):
    print(k, len(seen[k]))
    for v in sorted(seen[k])[:4]:
        print('   ', v)

# EEPROM backup
raw = (ROOT / 'backup-20261222-203654/raw.bin').read_bytes()
print('\nbackup raw.bin size', len(raw), 'first 32', raw[:32].hex(' '))
man = (ROOT / 'backup-20261222-203654/manifest.json').read_text()
print('manifest head:', man[:300].replace('\n', ' '))
