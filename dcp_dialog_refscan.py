import struct
d=open('/home/xdien/zac-chs-re-ghidra/DCP680.exe','rb').read()
# .text raw 0x1000..0x3bc000, VA 0x401000
for did in [100,101,102,104,108,109,110,115,136,144,170,227,269,270,369,370,382,522,653,666,675,676,711,719,30721,30722,30723]:
    pat=b'\x68'+struct.pack('<I',did)
    hits=[]
    s=0
    while True:
        j=d.find(pat,s,0x3bc000)
        if j<0: break
        hits.append(0x401000+(j-0x1000))
        s=j+1
    # only report if a few hits
    print("DID %-6d push hits %d %s" % (did,len(hits),' '.join('0x%x'%h for h in hits[:8])))
