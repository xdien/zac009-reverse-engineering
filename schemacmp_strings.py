#!/usr/bin/env python3
import re
data = open('/home/xdien/zac-chs-re-ghidra/DCP680.exe', 'rb').read()
lo, hi = 0x3bfc00, 0x3c0800
chunk = data[lo:hi]
# null-terminated ascii strings
for m in re.finditer(rb'[\x20-\x7e]{2,}', chunk):
    s = m.group().decode()
    if len(s) >= 2:
        print("0x%06x len=%3d %r" % (lo + m.start(), len(s), s))
