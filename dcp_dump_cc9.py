import struct,re
d=open('/home/xdien/zac-chs-re-ghidra/DCP680.exe','rb').read()
def va2off(va): return 0x3bc000+(va-0x7bc000)
for va in range(0x7cc900,0x7ccb80,16):
    o=va2off(va)
    b=d[o:o+16]
    asc=''.join(chr(c) if 32<=c<127 else '.' for c in b)
    print("%08x: %-47s  %s" % (va, b.hex(' '), asc))
print("--- dwords 0x7cc9e0..0x7ccb60 ---")
for va in range(0x7cc9c0,0x7ccb60,4):
    v=struct.unpack_from('<I',d,va2off(va))[0]
    print("%08x: %d (0x%x)" % (va,v,v))
