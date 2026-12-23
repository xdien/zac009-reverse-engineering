
import re, t5_disasm as d
for line in open("t5_msgmap108.txt"):
    m=re.match(r"\s*(\d+) msg=\S+ code=\S+ id=(\d+)-(\d+).*pfn=0x([0-9a-f]+)", line)
    if not m: continue
    idx,lo,hi,p=m.groups(); p=int(p,16)
    tgt=d.thunk_target(p)
    print(f"{idx:>3} {int(lo):5d} pfn={p:08x} tgt={tgt if isinstance(tgt,tuple) else '%08x'%tgt}")
