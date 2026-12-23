#!/usr/bin/env python3
import json, struct, sys, bisect
d=open('/home/xdien/zac-chs-re-ghidra/DCP680.exe','rb').read()
def va2off(va):
    if 0x401000<=va<0x7bc000: return 0x1000+(va-0x401000)
    return None
def resolve(va):
    cur=va; path=[]
    for _ in range(4):
        o=va2off(cur)
        if o is None: break
        if d[o]==0xe9:
            rel=struct.unpack_from('<i',d,o+1)[0]
            path.append(cur); cur=cur+5+rel
        else: break
    return cur,path
ins={}
for line in open('/home/xdien/zac-chs-re-ghidra/out/full_disasm.txt'):
    if not line.startswith('  '): continue
    parts=line.rstrip('\n').split('\t')
    if len(parts)<2: continue
    a=parts[0].strip().rstrip(':')
    try: va=int(a,16)
    except: continue
    if not (0x401000<=va<0x7bc000): continue
    text=parts[-1].strip()
    if not text: continue
    toks=text.split(None,1)
    mn=toks[0]; op=toks[1] if len(toks)>1 else ''
    ins[va]=(mn,op)
addrs=sorted(ins)
def summary(addr, maxn=200):
    idx=bisect.bisect_left(addrs, addr)
    pushes=[]; calls=[]; movs=[]; jmps=[]
    n=0
    while idx<len(addrs) and n<maxn:
        va=addrs[idx]; mn,op=ins[va]
        if va > addr+0x300: break
        if mn in ('ret','retn','retf'): break
        if mn.startswith('push'): pushes.append(op)
        elif mn.startswith('call'): calls.append(op)
        elif mn.startswith('jmp'):
            jmps.append(op); break
        elif mn.startswith(('mov','lea')): movs.append(op)
        idx+=1; n+=1
    return pushes,calls,jmps,movs
maps=json.load(open('/home/xdien/.hermes/cache/scratch/zac009/dcp_msgmaps.json'))
for m in maps:
    if sys.argv[1:] and m['va'] not in sys.argv[1:]: continue
    print("=== MAP", m['va'], "n=", len(m['entries']))
    for e in m['entries']:
        msg,code,id_,last,sig,pfn=e
        real,path=resolve(pfn)
        pushes,calls,jmps,movs=summary(real)
        # show last push (arg) and calls
        print("  msg=0x%x code=0x%x id=%d->%d pfn=0x%x real=0x%x pushes=%s calls=%s jmps=%s" % (
            msg,code,id_,last,pfn,real,pushes[:8],calls[:6],jmps[:2]))
