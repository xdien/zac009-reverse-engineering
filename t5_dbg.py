
import struct, t5_rsrc as R
data, rs_rva, rs_sz, secs = R.load_pe(); base=R.rva2off(rs_rva,secs)
for lname, blob in R.walk_res_id(data, base, 5, 108, secs):
    print(len(blob))
    for off in range(0,64,2):
        print(off, blob[off:off+2].hex(), struct.unpack_from("<H",blob,off)[0])
    print("ver,sig", struct.unpack_from("<HH",blob,0))
    print("he,lp/off..", struct.unpack_from("<III",blob,4))
    print("cdit at 16", struct.unpack_from("<H",blob,16))
    print("xycxcy at 18", struct.unpack_from("<hhhh",blob,18))
    print("words 26..", [struct.unpack_from("<H",blob,26+i*2)[0] for i in range(12)])
