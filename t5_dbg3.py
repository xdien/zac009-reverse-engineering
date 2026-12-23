
import t5_rsrc as R
data, rs_rva, rs_sz, secs = R.load_pe(); base=R.rva2off(rs_rva,secs)
for lname, b in R.walk_res_id(data, base, 5, 108, secs):
    idx=b.find("Source".encode("utf-16le"))
    print("Source title at", idx)
    print(b[idx-48:idx+40].hex(" "))
    print(b[idx-48:idx+40].decode("utf-16le","replace"))
