
import collections, sys
want=sys.argv[1:] or ["1e60","1e61","1e62","1e64","1e68","1e6a","1e6b","1e6c","1e6e","1e70","1e72","1e74","1e76","1e78","1e7a","1e7c","1e7f","1e80","1e84","1e85","1e88","1e8c","1e94","1e98","1e9c","1ea4","1ea8","1eac","1eb0"]
txt=open("/home/xdien/.hermes/cache/scratch/zac009/t5_scan_fields.txt").read().splitlines()
cur=None; d=collections.OrderedDict()
for ln in txt:
    if ln.startswith("=== SCALAR 0x"):
        cur=ln.split("0x")[1].split()[0]
        d[cur]=[]
    elif ln.startswith("=== ADDR"):
        cur=None
    elif cur and ln.strip():
        d[cur].append(ln.strip())
for k in want:
    v=d.get(k,[])
    print("### 0x"+k, len(v))
    for x in v:
        print("  ",x[:170])
