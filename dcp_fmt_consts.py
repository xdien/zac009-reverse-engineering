import struct
d=open('/home/xdien/zac-chs-re-ghidra/DCP680.exe','rb').read()
def rd(va,n=16):
    o=0x3bc000+(va-0x7bc000); return d[o:o+n]
for va,label in [(0x7c2c78,'x0.1?'),(0x7c66b0,'offset?'),(0x7be310,'time const?')]:
    b=rd(va); print(hex(va),label,b[:8].hex(),struct.unpack('<d',b[:8])[0])
for va in range(0x7bfe40,0x7bfec0,4):
    print(hex(va), rd(va,4))
