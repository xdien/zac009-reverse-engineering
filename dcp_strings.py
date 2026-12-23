#!/usr/bin/env python3
"""Dump DCP680 RT_STRING tables and other string/custom resources."""
import struct, json, re
PATH='/home/xdien/zac-chs-re-ghidra/DCP680.exe'
d=open(PATH,'rb').read()
SECS=[('.text',0x401000,0x3baf20,0x1000,0x3bb000),
      ('.rdata',0x7bc000,0x45102,0x3bc000,0x46000),
      ('.data',0x802000,0x2b0e8,0x402000,0x1b000),
      ('.idata',0x82e000,0x6d20,0x41d000,0x7000),
      ('.rsrc',0x835000,0x214ffb6,0x424000,0x2150000),
      ('.reloc',0x2985000,0x39aee,0x2574000,0x3a000)]
def off2va(fo):
    for nm,va,vs,rp,rs in SECS:
        if rp <= fo < rp+rs: return va + (fo-rp)
    return None
def va2off(va):
    for nm,sva,vsz,rp,rsz in SECS:
        if sva <= va < sva+max(vsz,rsz): return rp + (va-sva)
    return None
R=0x424000
IB=0x400000
def rd_rs(off):
    c=struct.unpack_from('<H',d,off)[0]
    if c&0x8000:
        noff=R+(c&0x7fff); n=struct.unpack_from('<H',d,noff)[0]
        return d[noff+2:noff+2+2*n].decode('utf-16le','replace')
    return None
def it(off,path=()):
    nn,ni=struct.unpack_from('<HH',d,off+12)
    for i in range(nn+ni):
        nmv,dv=struct.unpack_from('<II',d,off+16+i*8)
        nm=rd_rs(R+(nmv&0x7fffffff)) if nmv&0x80000000 else nmv
        if dv&0x80000000:
            yield from it(R+(dv&0x7fffffff), path+(nm,))
        else:
            doff=R+dv; drva,dsz,cp,res=struct.unpack_from('<IIII',d,doff)
            fo=va2off(IB+drva)
            yield (path+(nm,), fo, dsz, cp)
res=list(it(R))
print("total res", len(res))
from collections import Counter
print("types", Counter(p[0] for p,_,_,_ in res))

strings={}
for p,fo,sz,cp in res:
    if p[0]==6:
        block=p[1]
        buf=d[fo:fo+sz]
        pos=0; idx=0
        while pos+2 <= len(buf) and idx<16:
            ln=struct.unpack_from('<H',buf,pos)[0]; pos+=2
            s=buf[pos:pos+2*ln].decode('utf-16le','replace'); pos+=2*ln
            sid=block*16+idx
            strings[sid]=s
            idx+=1
print("string entries", len(strings))
json.dump(strings, open('/home/xdien/.hermes/cache/scratch/zac009/dcp_rtstrings.json','w'), indent=1, ensure_ascii=False)
keys=['delay','pol','mute','gain','threshold','attach','release','attack','hpf','lpf','oct','freq','type','slope','limit','compress','eq','q','filter','level','phase','mono','in ','out']
print("\n=== matching RT_STRING entries ===")
for sid,s in sorted(strings.items()):
    low=s.lower()
    if any(k in low for k in keys) and len(s)<80:
        print("  id=%d (0x%x): %r" % (sid, sid, s))

# custom/other type names
other=[ (p,fo,sz) for p,fo,sz,cp in res if p[0] not in (1,2,3,4,5,6,9,12,14,16,24) ]
print("\ncustom types count", len(other), "examples:")
for p,fo,sz in other[:20]:
    print("  ", p, "size", sz, "head", d[fo:fo+16].hex())
