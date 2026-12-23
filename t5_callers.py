
import re, sys, bisect
import t5_disasm as d
c=d.load(); rows=c["rows"]; addrs=c["addrs"]
targets=set(int(x,16) for x in sys.argv[1:])
def calls():
    out=[]
    for a,b,t in rows:
        m=re.match(r"call\s+0x([0-9a-f]+)", t)
        if m:
            dst=int(m.group(1),16); tg=d.thunk_target(dst)
            if isinstance(tg,int) and tg in targets:
                out.append((tg,a,dst))
    return out
# function start heuristic: nearest preceding int3 padding / alignment? use ghidra? print addr only first
fns={}
for tg,a,dst in calls():
    print("target %x called from %08x (via %x)"%(tg,a,dst))
