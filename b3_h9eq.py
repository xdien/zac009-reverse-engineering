#!/usr/bin/env python3
import struct
from pathlib import Path
ROOT = Path('/home/xdien/.hermes/cache/scratch/zac009')
b = (ROOT/'preset-mode4/bank-04.bin').read_bytes()
base = 8*296
for r in range(31):
    f,g,q,p = struct.unpack('<4H', b[base+r*8:base+r*8+8])
    print(r, f, g, q, p)
