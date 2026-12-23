
import re, struct, t5_rsrc as R
data,_,_,secs=R.load_pe()
def off2rva(off):
    for va,sz,roff in secs:
        if roff<=off<roff+sz: return 0x400000+va+(off-roff)
def va2off(va):
    return R.rva2off(va-0x400000,secs)
for center in [0x7bfe40,0x7c2fc0,0x7c66a0,0x7bc7f0]:
    o=va2off(center); print("=== around",hex(center))
    # scan ascii strings in +-0x100
    for m in re.finditer(rb"[ -~]{3,}", data[o-0x80:o+0x120]):
        print(" ",hex(center-0x80+m.start()),repr(m.group().decode()))
