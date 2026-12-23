import struct
from pathlib import Path
ROOT = Path(__file__).resolve().parent
m2 = (ROOT/'python-zac009/export-01/bank-04.bin').read_bytes()
m4 = (ROOT/'preset-mode4/bank-04.bin').read_bytes()
for tag, d in (('m2', m2), ('m4', m4)):
    for bi in (0, 8):
        print('==', tag, 'block', bi)
        for r in range(31):
            b = d[bi*296 + r*8: bi*296 + r*8 + 8]
            print('r%02d' % r, ' '.join('%02x' % x for x in b), struct.unpack('<HHHBB', b))
