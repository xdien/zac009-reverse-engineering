
import struct, t5_rsrc as R
data, rs_rva, rs_sz, secs = R.load_pe()
off=R.rva2off(0x7be970-0x400000, secs)
code_names={0:"EN_SETFOCUS/BN_CLICKED",1:"EN_KILLFOCUS/CBN_SELCHANGE/EN_CHANGE",2:"EN_CHANGE",0x300:"EN_CHANGE"}
rows=[]
for i in range(127):
    msg,code,nid,last,sig,pfn=struct.unpack_from("<IIIIII", data, off+i*24)
    rows.append((i,msg,code,nid,last,sig,pfn))
# group by pfn thunk? print all in compact lines grouped by id
for r in rows:
    i,msg,code,nid,last,sig,pfn=r
    print("%3d msg=%#x code=%#x id=%d-%d sig=%#x pfn=%#x"%(i,msg,code,nid,last,sig,pfn))
