import re
d=open('/home/xdien/zac-chs-re-ghidra/DCP680.exe','rb').read()
# .rdata raw 0x3bc000 -> VA 0x7bc000
lo_va, hi_va = 0x7c2800, 0x7c3100
fo = 0x3bc000 + (lo_va - 0x7bc000)
seg = d[fo:fo + (hi_va-lo_va)]
for m in re.finditer(rb'[\x20-\x7e]{2,}', seg):
    va = lo_va + m.start()
    print("0x%08x %r" % (va, m.group().decode('latin1')))
