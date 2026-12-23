#!/usr/bin/env python3
"""Correlate MFC message-map entries (from dcp_msgmaps.json) with dialog controls."""
import json
maps=json.load(open('/home/xdien/.hermes/cache/scratch/zac009/dcp_msgmaps.json'))
dlgs=json.load(open('/home/xdien/.hermes/cache/scratch/zac009/dcp_dialogs.json'))

# index dialog controls
ctrl2dlg={}
for did,dlg in dlgs.items():
    for it in dlg['items']:
        ctrl2dlg.setdefault(it['id'],[]).append((did,it['cls'],it['text'],it['style']))

print("=== message maps with id overlap to dialogs ===")
for m in maps:
    ids=[e[2] for e in m['entries'] if e[2]!=0]
    cand={}
    for i in ids:
        for did,cls,txt,st in ctrl2dlg.get(i,[]):
            cand.setdefault(did,0); cand[did]+=1
    n=len(m['entries'])
    top=sorted(cand.items(), key=lambda kv:-kv[1])[:4]
    print("MAP %s n=%d ids=%d..%d topdialogs=%s" % (m['va'], n, min(ids) if ids else 0, max(ids) if ids else 0, top))
    if m['va'] in ('0x7be970','0x7bcc68','0x7bd1b8','0x7be0c0','0x7be740'):
        print("   sample controls:")
        for i in ids[:12]:
            for did,cls,txt,st in ctrl2dlg.get(i,[])[:3]:
                print("     id=%d dlg=%s cls=%s text=%r" % (i,did,cls,txt))
