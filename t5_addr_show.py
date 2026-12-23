
import collections
txt=open("/home/xdien/.hermes/cache/scratch/zac009/t5_scan_fields.txt").read().splitlines()
cur=None; d=collections.OrderedDict()
for ln in txt:
    if ln.startswith("=== ADDR 0x"):
        cur="0x"+ln.split("0x")[1].split()[0]; d[cur]=[]
    elif ln.startswith("=== "):
        cur=None
    elif cur and ln.strip():
        d[cur].append(ln.strip())
for k,v in d.items():
    print("###",k,len(v))
    for x in v[:40]:
        print("  ",x[:180])
