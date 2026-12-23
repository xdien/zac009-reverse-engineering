#!/usr/bin/env python3
"""Scan DCP680.exe for MFC AFX_MSGMAP_ENTRY tables and export control-ID -> handler."""
import struct, json
PATH='/home/xdien/zac-chs-re-ghidra/DCP680.exe'
d=open(PATH,'rb').read()
SECS=[('.text',0x401000,0x3baf20,0x1000,0x3bb000),
      ('.rdata',0x7bc000,0x45102,0x3bc000,0x46000),
      ('.data',0x802000,0x2b0e8,0x402000,0x1b000),
      ('.idata',0x82e000,0x6d20,0x41d000,0x7000),
      ('.rsrc',0x835000,0x214ffb6,0x424000,0x2150000),
      ('.reloc',0x2985000,0x39aee,0x2574000,0x3a000)]
def va2off(va):
    for nm,sva,vsz,rp,rsz in SECS:
        if sva <= va < sva+max(vsz,rsz): return rp+(va-sva)
    return None
def off2va(fo):
    for nm,sva,vsz,rp,rsz in SECS:
        if rp<=fo<rp+rsz: return sva+(fo-rp)
    return None

MSGS={0x111,0x113,0x114,0x115,0x100,0x101,0x102,0x103,0x104,0x105,0x106,0x107,0x108,0x109,0x10a,
      0x4e,0x4f,0x1,0x2,0x3,0x5,0x6,0xf,0x14,0x20,0x21,0x22,0x200,0x201,0x202,0x203,0x204,0x205,
      0x20a,0x210,0x211,0x212,0x213,0x214,0x215,0x216,0x217,0x300,0x301,0x302,0x303,0x304,0x305,
      0x306,0x307,0x308,0x309,0x30a,0x30b,0x30c,0x30d,0x30e,0x30f,0x310,0x311,0x312,0x313,0x314,
      0x400,0x401,0x402,0x403,0x404,0x405,0x406,0x407,0x408,0x409,0x40a,0x40b,0x40c,0x40d,0x40e,0x40f}
def valid_entry(fo):
    if fo+24>len(d): return None
    msg,code,id_,last,sig,pfn=struct.unpack_from('<IIIIII',d,fo)
    if msg not in MSGS: return None
    if sig>0x100: return None
    if not (0x401000 <= pfn < 0x7bc000): return None
    if id_>0x100000 or last>0x100000: return None
    return (msg,code,id_,last,sig,pfn)

# entry arrays are consecutive 24-byte records ending with 24 zero bytes; align 4
runs=[]
i=0
while i < len(d)-24:
    if d[i:i+24]==b'\0'*24:
        # possible terminator; check preceding entries
        j=i-24; ents=[]
        while j>=0:
            e=valid_entry(j)
            if not e: break
            ents.append((j,e)); j-=24
        if len(ents)>=1:
            ents.reverse()
            # confirm alignment and contiguous from start to terminator
            if ents[0][0]+24*len(ents)==i:
                runs.append((ents[0][0], i, [e for _,e in ents]))
                i = i+24
                continue
    i+=4

# dedupe overlapping
print("message map candidate runs:", len(runs))
out=[]
for start,end,ents in runs:
    va=off2va(start)
    out.append({'va':hex(va) if va else None,'file':hex(start),'n':len(ents),'entries':ents})
    print("MAP @%s file=0x%x n=%d" % (hex(va) if va else None, start, len(ents)))
    for (msg,code,id_,last,sig,pfn) in ents:
        print("   msg=0x%x code=0x%x id=%d last=%d sig=%d pfn=0x%x" % (msg,code,id_,last,sig,pfn))
json.dump(out, open('/home/xdien/.hermes/cache/scratch/zac009/dcp_msgmaps.json','w'), indent=1)
