import json
dlgs=json.load(open('/home/xdien/.hermes/cache/scratch/zac009/dcp_dialogs.json'))
for did in ['136','382','522','675','653','108','101']:
    d=dlgs[did]
    ids=sorted(set(it['id'] for it in d['items']))
    print("DLG",did,"n",len(ids),"range",ids[0],"..",ids[-1])
    print(" ids:", ids[:80], "..." if len(ids)>80 else "")
