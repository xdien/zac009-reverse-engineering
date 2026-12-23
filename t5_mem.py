
import struct, sys
import t5_rsrc as R
pe=R.load_pe("/home/xdien/zac-chs-re-ghidra/DCP680.exe")
def read(va,n): return R.rva2off(pe, va-0x400000, n)
def cstr(va):
    b=read(va,256)
    return b.split(b"\0")[0].decode("latin1","replace")
def wstr(va):
    b=read(va,512); out=[]
    for i in range(0,len(b)-1,2):
        w=struct.unpack_from("<H",b,i)[0]
        if w==0: break
        out.append(chr(w))
    return "".join(out)
if __name__=="__main__":
    for a in sys.argv[1:]:
        va=int(a,16)
        b=read(va,32)
        print(hex(va), b.hex(" "))
        print("  cstr:",repr(cstr(va)))
        if all(32<=x<127 or x==0 for x in b[:16]): print("  wstr:",repr(wstr(va)))
        
