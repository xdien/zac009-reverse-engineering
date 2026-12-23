
import re, t5_disasm as d
# map id -> wrapper
recs=[]
for line in open("t5_msgmap108.txt"):
    m=re.match(r"\s*(\d+) msg=\S+ code=\S+ id=(\d+)-(\d+).*pfn=0x([0-9a-f]+)", line)
    if not m: continue
    idx,lo,hi,p=m.groups(); p=int(p,16); tgt=d.thunk_target(p)
    if isinstance(tgt,tuple): tgt=0
    recs.append((int(idx),int(lo),tgt))
leaves={}
for idx,i,tgt in recs:
    rows=d.disasm(tgt,40)
    leaf=None; ch=None; lastpush=None
    for a,b,t in rows:
        # resolve call target from bytes
        bb=bytes.fromhex(b)
        if bb[0]==0xe8 and len(bb)>=5:
            rel=int.from_bytes(bb[1:5],"little",signed=True)
            ct=a+5+rel
            lt=d.thunk_target(ct)
            if isinstance(lt,int) and 0x43a000<=lt<0x43d000:
                leaf=lt; ch=lastpush
        elif t.startswith("push ") and "0x" in t:
            try: lastpush=int(t.split("0x")[1],16)
            except: pass
        elif t.startswith("push ") and t.strip()=="push   0x0":
            lastpush=0
    leaves.setdefault((leaf,ch),[]).append(i)
for (leaf,ch),ids in sorted(leaves.items(), key=lambda kv: kv[0][0] or 0):
    print("leaf=%s ch=%s ids=%s"%(hex(leaf) if leaf else leaf,ch,ids))
