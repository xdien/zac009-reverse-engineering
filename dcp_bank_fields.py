#!/usr/bin/env python3
"""List all direct displacements in DCP680 disasm that fall in the 296B bank region."""
import re
BASE=0x81D9E8
END=BASE+8*0x128
REGION=re.compile(r'0x(81[0-9a-f]{4})')
lines=[]
# parse objdump lines
cur_func=None
for line in open('/home/xdien/zac-chs-re-ghidra/out/full_disasm.txt'):
    if not line.startswith('  '): continue
    parts=line.rstrip('\n').split('\t')
    if len(parts)<2: continue
    addr_s=parts[0].strip().rstrip(':')
    try: va=int(addr_s,16)
    except: continue
    text=parts[-1].strip()
    if not text: continue
    for m in REGION.finditer(text):
        a=int(m.group(1),16)
        if BASE <= a < END:
            off=a-BASE
            lines.append((va,a,off,text))
            break
from collections import defaultdict
byoff=defaultdict(list)
for va,a,off,text in lines:
    byoff[off].append((va,text))
print("total instructions touching 296B bank direct:", len(lines), "unique record offsets:", len(byoff))
for off in sorted(byoff):
    print("\nOFF 0x%03x:" % off)
    for va,text in byoff[off][:12]:
        print("   0x%06x: %s" % (va,text))
