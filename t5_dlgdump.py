
import t5_rsrc as R, struct
data, rs_rva, rs_sz, secs = R.load_pe()
base = R.rva2off(rs_rva, secs)
for did in [108,676,136,382,522]:
    for lname, blob in R.walk_res_id(data, base, 5, did, secs):
        print("====",did,lname,len(blob))
        print(blob[:64].hex(" "))
        try:
            print(R.parse_dialog(blob))
        except Exception as e: print("ERR",e)
