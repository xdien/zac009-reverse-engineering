
import re
txt=open("/home/xdien/.hermes/cache/scratch/zac009/dcp_108_handlers.txt").read()
blocks=re.split(r"===== FUNCTION ", txt)
out=[]
for b in blocks[1:]:
    name=re.match(r"(\S+) @ (\S+)",b)
    nm=name.group(1) if name else "?"
    calls=re.findall(r"thunk_FUN_([0-9a-f]+)\(([^)]*)\)", b)
    # only wrappers (small)
    if len(b)<1800:
        out.append((nm, b[:0], calls))
from collections import defaultdict
d=defaultdict(list)
for nm,_,calls in out:
    key=str(calls)
    d[key].append(nm)
for k,v in d.items():
    print(len(v), k, "->", ",".join(v))
