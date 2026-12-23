
import re, collections
txt=open("/home/xdien/.hermes/cache/scratch/zac009/t5_scan_fields.txt").read().splitlines()
cur=None; d=collections.OrderedDict()
for ln in txt:
    if ln.startswith("=== "):
        cur=ln.strip("= "); d[cur]=[]
    elif cur and ln.strip():
        d[cur].append(ln)
for k,v in d.items():
    if k.startswith("SCALAR"):
        funcs=collections.Counter()
        for x in v:
            m=re.search(r"\[([^@\]]+)@", x)
            funcs[m.group(1) if m else "?"]+=1
        print(k, len(v), dict(funcs))
    else:
        print(k, len(v))
        for x in v[:12]: print("   ",x)
