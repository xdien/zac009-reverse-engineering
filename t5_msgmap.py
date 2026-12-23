
import struct, t5_rsrc as R
data, rs_rva, rs_sz, secs = R.load_pe()
va=0x7be970
off=R.rva2off(va-0x400000, secs)
print("off",off)
# try 24-byte entries
for i in range(127+9):
    vals=struct.unpack_from("<IIIIII", data, off+i*24)
    msg,code,nid,last,sig,pfn=vals
    if i<4 or i>124:
        print(i, "msg=%#x code=%#x id=%d last=%d sig=%#x pfn=%#x"%(msg,code,nid,last,sig,pfn))
