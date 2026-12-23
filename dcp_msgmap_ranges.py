import json
maps=json.load(open('/home/xdien/.hermes/cache/scratch/zac009/dcp_msgmaps.json'))
for m in maps:
    for e in m['entries']:
        msg,code,id_,last,sig,pfn=e
        if id_!=last and (id_ or last):
            print("RANGE", m['va'], "msg=0x%x code=0x%x id=%d last=%d sig=%s pfn=0x%x"%(msg,code,id_,last,sig,pfn))
print("--- entries with id in 4000..6000 or 3000..4000 ---")
for m in maps:
    ids=[(e[0],e[1],e[2],e[3],e[5]) for e in m['entries'] if 4000<=e[2]<=6000 or 3000<=e[2]<=4000]
    if ids:
        print(m['va'], "n=",len(m['entries']), ids[:30])
