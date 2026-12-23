
import t5_rsrc as R
data, rs_rva, rs_sz, secs = R.load_pe(); base=R.rva2off(rs_rva,secs)
for lname, b in R.walk_res_id(data, base, 5, 108, secs):
    for off in range(48, 230, 16):
        print("%04x: %s" % (off, b[off:off+16].hex(" ")))
