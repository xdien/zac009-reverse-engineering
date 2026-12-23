import re
from collections import defaultdict
groups=defaultdict(list)
lines=open('/home/xdien/.hermes/cache/scratch/zac009/dcp_stub108.out').read().splitlines()
cur=None
for ln in lines:
    m=re.search(r'msg=0x(\w+) code=0x(\w+) id=(\d+)->(\d+) pfn=(0x\w+) real=(0x\w+) pushes=\[(.*?)\] calls=\[(.*?)\]', ln)
    if not m: continue
    msg,code,id_,last,pfn,real,pushes,calls=m.groups()
    call_list=[c.strip().strip("'") for c in calls.split(",") if c.strip()]
    # pick first call hex
    target=None
    for c in call_list:
        if c.startswith('0x') and c!='0x542990': target=c; break
    # index = last push hex not register (the '0xN' at end)
    push_list=[p.strip().strip("'") for p in pushes.split(",")]
    idx=None
    for p in reversed(push_list):
        if p.startswith('0x'):
            idx=p; break
    groups[(f'msg{msg}',f'code{code}',f'real{real}',f'call{target}')].append((int(id_),code,idx,pfn,real,target))
for k,v in groups.items():
    ids=[x[0] for x in v]
    print(k, "n=",len(v), "ids=",ids[:20], "idxs=",[x[2] for x in v][:12])
