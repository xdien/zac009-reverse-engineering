import json,sys,struct
d=open('/home/xdien/zac-chs-re-ghidra/DCP680.exe','rb').read()
def va2off(va):
    if 0x401000<=va<0x7bc000: return 0x1000+(va-0x401000)
    return None
def resolve(va):
    seen=[]; cur=va
    while True:
        o=va2off(cur)
        if o is None: break
        b=d[o:o+5]
        if b and b[0]==0xe9:
            rel=struct.unpack_from('<i',b,1)[0]
            tgt=cur+5+rel
            seen.append((cur,tgt)); cur=tgt
            if len(seen)>5: break
        else:
            break
    return cur,seen
if __name__=='__main__':
    maps=json.load(open('/home/xdien/.hermes/cache/scratch/zac009/dcp_msgmaps.json'))
    want=sys.argv[1]
    for m in maps:
        if m['va']==want:
            tgts=sorted(set(resolve(e[5])[0] for e in m['entries']))
            print(",".join("0x%x"%a for a in tgts))
