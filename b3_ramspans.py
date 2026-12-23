#!/usr/bin/env python3
"""Show nonzero spans in init RAM snapshots and RAM-related main init loops."""
from pathlib import Path
ROOT = Path('/home/xdien/.hermes/cache/scratch/zac009')
for name in ('verified-run/evidence/app_init_ram.bin','verified-run/evidence/boot_init_ram.bin'):
    b=(ROOT/name).read_bytes()
    nz=[i for i,x in enumerate(b) if x]
    print(name, 'size', len(b), 'nonzero', len(nz))
    if nz:
        print('  first/last nonzero offset:', hex(nz[0]), hex(nz[-1]))
        # spans with gap>16
        spans=[]; st=nz[0]; prev=nz[0]
        for i in nz[1:]:
            if i-prev>16:
                spans.append((st,prev)); st=i
            prev=i
        spans.append((st,prev))
        print('  spans (RAM 0x20000000+off):', [(hex(0x20000000+a), hex(0x20000000+b)) for a,b in spans])
