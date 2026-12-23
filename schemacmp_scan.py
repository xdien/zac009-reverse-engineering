#!/usr/bin/env python3
"""Search DCP680.exe for DSP parameter schema strings/clusters."""
import re
data = open('/home/xdien/zac-chs-re-ghidra/DCP680.exe', 'rb').read()
pats = [b'EQ1 Gain', b'HPF_Freq', b'Delay', b'Threshold', b'DCP68C', b'Mute', b'Level_Delay', b'Channel Map', b'Filter.cpp', b'XOver', b'Xover', b'X-Over', b'Phase', b'PHASE', b'Limiter', b'Compressor']
for pat in pats:
    hits = [m.start() for m in re.finditer(re.escape(pat), data)]
    print("=== %r count=%d" % (pat, len(hits)))
    for j in hits[:5]:
        s = data[max(0, j-100):j+220]
        printable = ''.join(chr(c) if 32 <= c < 127 else '.' for c in s)
        print("  0x%x: %s" % (j, printable))
