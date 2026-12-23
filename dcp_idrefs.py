#!/usr/bin/env python3
import json, re, sys
dlgs=json.load(open('/home/xdien/.hermes/cache/scratch/zac009/dcp_dialogs.json'))
did=sys.argv[1]
ids=set(it['id'] for it in dlgs[did]['items'])
print("dialog", did, "ids", len(ids))
# parse full_disasm .text
hits={}
for line in open('/home/xdien/zac-chs-re-ghidra/out/full_disasm.txt'):
    if not line.startswith('  '): continue
    parts=line.rstrip('\n').split('\t')
    if len(parts)<2: continue
    a=parts[0].strip().rstrip(':')
    try: va=int(a,16)
    except: continue
    if not (0x401000<=va<0x7bc000): continue
    text=parts[-1].strip()
    for m in re.finditer(r'0x([0-9a-f]+)', text):
        v=int(m.group(1),16)
        if v in ids:
            hits.setdefault(v,[]).append((va,text))
for i in sorted(hits):
    print("ID %d (0x%x) x%d" % (i, i, len(hits[i])))
    for va,text in hits[i][:4]:
        print("   0x%06x: %s" % (va,text))
print("ids never as imm:", sorted(ids-set(hits)))
