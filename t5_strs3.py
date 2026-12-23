
import re, t5_rsrc as R
data,_,_,secs=R.load_pe()
def va2off(va): return R.rva2off(va-0x400000,secs)
for center in [0x7c66b0,0x7c2fd0,0x7bc810]:
    o=va2off(center); print("===",hex(center))
    for m in re.finditer(rb"[ -~]{2,}", data[o:o+0x80]):
        print(" %x %r"%(center+m.start(), m.group().decode()))
