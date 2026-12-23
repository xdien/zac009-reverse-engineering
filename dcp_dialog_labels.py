import json
dlgs=json.load(open('/home/xdien/.hermes/cache/scratch/zac009/dcp_dialogs.json'))
for did in sorted(dlgs, key=lambda x:int(x)):
    d=dlgs[did]
    labels=[it for it in d['items'] if it['text'].strip()]
    print("=== DIALOG %s title=%r items=%d nonempty=%d ===" % (did,d['title'],len(d['items']),len(labels)))
    seen=set()
    for it in labels:
        t=it['text']
        if t in seen: continue
        seen.add(t)
        print("  id=%-6s cls=%-14s text=%r" % (it['id'], it['cls'], t))
