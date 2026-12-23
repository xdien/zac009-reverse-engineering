#!/usr/bin/env python3
import struct
PATH='/home/xdien/zac-chs-re-ghidra/DCP680.exe'
d=open(PATH,'rb').read()
base=0x424000
print("rsrc head:", d[base:base+64].hex())
n_named,n_id=struct.unpack_from('<HH',d,base+12)
print("n_named",n_named,"n_id",n_id)
def rdname(off):
    c=struct.unpack_from('<H',d,off)[0]
    if c&0x8000:
        noff=base+(c&0x7fff)
        n=struct.unpack_from('<H',d,noff)[0]
        s=d[noff+2:noff+2+2*n].decode('utf-16le','replace')
        return s,off+2
    return '#%d'%c, off+2
for i in range(n_named+n_id):
    nm,dv=struct.unpack_from('<II',d,base+16+i*8)
    if nm&0x80000000:
        s,_=rdname(base+(nm&0x7fffffff))
    else:
        s='#%d'%nm
    print(i,repr(s),hex(dv))
    if dv&0x80000000:
        sub=base+(dv&0x7fffffff)
        nn,ni=struct.unpack_from('<HH',d,sub+12)
        print("  sub n_named",nn,"n_id",ni,"head",d[sub:sub+24].hex())
        for j in range(min(nn+ni,8)):
            nm2,dv2=struct.unpack_from('<II',d,sub+16+j*8)
            if nm2&0x80000000:
                s2,_=rdname(base+(nm2&0x7fffffff))
            else:
                s2='#%d'%nm2
            print("   ",j,repr(s2),hex(dv2))
            if dv2&0x80000000:
                sub2=base+(dv2&0x7fffffff)
                nn2,ni2=struct.unpack_from('<HH',d,sub2+12)
                print("      leaf n",nn2,ni2,"head",d[sub2:sub2+24].hex())
                if nn2+ni2:
                    nm3,dv3=struct.unpack_from('<II',d,sub2+16)
                    print("      first leaf name",hex(nm3),hex(dv3))
