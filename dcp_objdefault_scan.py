import struct
d=open('/home/xdien/zac-chs-re-ghidra/DCP680.exe','rb').read()
SECS=[('.rdata',0x7bc000,0x3bc000,0x46000),('.data',0x802000,0x402000,0x1b000)]
def off2va(fo):
    for nm,va,rp,rs in SECS:
        if rp<=fo<rp+rs: return va+(fo-rp)
    return None
def find_u16(v):
    pat=struct.pack('<H',v)
    out=[]; s=0
    while True:
        i=d.find(pat,s)
        if i<0: break
        va=off2va(i)
        if va: out.append(va)
        s=i+1
    return out
# find occurrences of 420 in .data/.rdata and print 40 bytes around as u16s
for v in (420,500,56,80,100,300):
    print("u16 %d occurrences (data/rdata): %d" % (v,len(find_u16(v))))
# search for sequence 420,56,100 or 420,56,500
for seq in ([420,56,100],[420,56,500],[80,50,16],[300,56,100],[56,100,300]):
    pat=b''.join(struct.pack('<H',x) for x in seq)
    s=0; hits=[]
    while True:
        i=d.find(pat,s)
        if i<0: break
        va=off2va(i)
        if va: hits.append(va)
        s=i+1
    print("seq",seq,"->",[hex(h) for h in hits])
# dump around first 420 hit in .data
hits=[]
s=0
pat=struct.pack('<H',420)
while True:
    i=d.find(pat,s,0x41d000)
    if i<0: break
    if off2va(i): hits.append(i)
    s=i+1
for i in hits[:10]:
    va=off2va(i)
    print("around 0x%x (off 0x%x):" % (va,i))
    print("  bytes:", d[i-16:i+48].hex())
    print("  u16:", " ".join("%d"%struct.unpack_from('<H',d,i-16+2*k)[0] for k in range(32)))
