#!/usr/bin/env python3
"""Search printable strings in flash for Bank03/input/EQ hints."""
import re
from pathlib import Path
ROOT = Path('/home/xdien/.hermes/cache/scratch/zac009')
fw = (ROOT / 'input/flash_64k.bin').read_bytes()
for m in re.finditer(rb'[ -~]{5,}', fw):
    s = m.group().decode()
    if re.search(r'(?i)(input|source|eq|surround|delay|phase|bank|preset|gain|output|level|mode)', s):
        print(hex(0x08000000 + m.start()), repr(s))
print('total printable runs', len(re.findall(rb'[ -~]{5,}', fw)))
