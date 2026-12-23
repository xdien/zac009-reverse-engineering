import json
d=json.load(open('/home/xdien/.hermes/cache/scratch/zac009/dcp_dialogs.json'))['108']
items=sorted(d['items'], key=lambda it:(it['y'], it['x'], it['id']))
for it in items:
    if it['text'].strip() or it['cls'] not in ('ORD:129','msctls_updown32'):
        print("y=%3d x=%3d w=%3d h=%3d id=%-5d %-16s style=0x%08x %r" % (
            it['y'],it['x'],it['cx'],it['cy'],it['id'],it['cls'],it['style'],it['text']))
