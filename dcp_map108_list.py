import json
maps=json.load(open('/home/xdien/.hermes/cache/scratch/zac009/dcp_msgmaps.json'))
dlgs=json.load(open('/home/xdien/.hermes/cache/scratch/zac009/dcp_dialogs.json'))
ctrl={it['id']:it for it in dlgs['108']['items']}
for m in maps:
    if m['va']=='0x7be970':
        for e in m['entries']:
            msg,code,id_,last,sig,pfn=e
            it=ctrl.get(id_,{})
            print("id=%-5d code=0x%-3x sig=%-2d pfn=0x%x cls=%-12s text=%r rect=%s,%s,%s,%s" % (
                id_,code,sig,pfn,it.get('cls','?'),it.get('text',''),it.get('x'),it.get('y'),it.get('cx'),it.get('cy')))
