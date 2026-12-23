
import t5_rsrc as R
data,_,_,secs=R.load_pe()
def vo(va): return R.rva2off(va-0x400000,secs)
def dump(va,n): print(hex(va), data[vo(va):vo(va)+n])
dump(0x7c66c0,0x38); dump(0x7c2fd8,0x50); dump(0x7c3010,0x20)
for va in [0x7c66d8,0x7c66e0,0x7c2ffc,0x7c3008,0x7c3010]:
    o=vo(va); e=data.index(b"\0",o); print(hex(va),repr(data[o:e]))
import struct
for va in [0x7c66b0,0x7be310,0x7c2c78,0x7c6708]:
    print("f32",hex(va),struct.unpack("<f",data[vo(va):vo(va)+4])[0],"f64",struct.unpack("<d",data[vo(va):vo(va)+8])[0])
