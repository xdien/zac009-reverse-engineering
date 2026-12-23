#!/usr/bin/env python3
"""Summarize parsed dialogs (from dcp_dialogs.json): ids, captions, controls."""
import json, sys
dlgs = json.load(open('/home/xdien/.hermes/cache/scratch/zac009/dcp_dialogs.json'))
out = open('/home/xdien/.hermes/cache/scratch/zac009/dcp_dialogs_summary.txt', 'w', encoding='utf-8', errors='backslashreplace')
for did in sorted(dlgs, key=lambda x: int(x)):
    d = dlgs[did]
    out.write("DIALOG id=%s title=%r cdit=%d ex=%s\n" % (did, d['title'], d['cdit'], d['ex']))
    for it in d['items']:
        out.write("  cid=%-10s cls=%-12r style=0x%08x text=%r rect=%d,%d,%d,%d\n" % (
            it['id'], it['cls'], it['style'], it['text'], it['x'], it['y'], it['cx'], it['cy']))
    out.write("\n")
out.close()
print("wrote summary", sum(len(d['items']) for d in dlgs.values()), "controls in", len(dlgs), "dialogs")
