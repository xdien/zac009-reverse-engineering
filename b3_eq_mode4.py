#!/usr/bin/env python3
"""Compare mode04 EQ (r00-r30) for H5..H10 to see bass-only H9 hypothesis."""
import struct
from pathlib import Path
ROOT = Path('/home/xdien/.hermes/cache/scratch/zac009')
b = (ROOT/'preset-mode4/bank-04.bin').read_bytes()
for i in [4,5,6,7,8,9]:
    base=i*296
    recs=[struct.unpack('<4H', b[base+r*8:base+r*8+8]) for r in range(31)]
    print('H',i+1)
    print('  freqs:', [x[0] for x in recs[:8]], '...', [x[0] for x in recs[-4:]])
    print('  gains:', [x[1] for x in recs])
    print('  Q:', set(x[2] for x in recs), 'pad:', set((x[3],) for x in recs))
