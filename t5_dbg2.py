
import struct, t5_rsrc as R
data, rs_rva, rs_sz, secs = R.load_pe(); base=R.rva2off(rs_rva,secs)
for lname, b in R.walk_res_id(data, base, 5, 108, secs):
    off=52
    for i in range(5):
        off=(off+3)&~3
        vals=struct.unpack_from("<IIhhhhH", b, off)
        print(i, "off", off, [hex(x) for x in vals])
        off+=18
        v=struct.unpack_from("<H", b, off)[0]
        print("  class first word", hex(v), "next", [hex(struct.unpack_from("<H",b,off+2*j)[0]) for j in range(4)])
        if v==0xffff:
            print("  atom", struct.unpack_from("<H",b,off+2)[0]); off+=4
        else:
            s,off=R.read_u16str(b,off); print("  clsstr",repr(s))
        s,off=R.read_u16str(b,off); print("  text",repr(s), "off",off)
        cd=struct.unpack_from("<H",b,off)[0]; off+=2+cd
        print("  cd",cd,"next off",off)
