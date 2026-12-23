import struct
from pathlib import Path

def blocks(path, size=296, n=10):
    b = Path(path).read_bytes()
    return [b[i*size:(i+1)*size] for i in range(n)]

m2 = blocks('python-zac009/export-01/bank-04.bin')
m4 = blocks('preset-mode4/bank-04.bin')
fw = Path('input/flash_64k.bin').read_bytes()
tpl = [fw[0x0800C58E-0x08000000+i*0x128:0x0800C58E-0x08000000+(i+1)*0x128] for i in range(10)]

def rec(b): return b[0x100:0x108]
def u(b): return struct.unpack('<4H', rec(b))

for name, bl in [('mode02', m2), ('mode04', m4), ('template', tpl)]:
    print('==', name)
    vals = [u(b) for b in bl]
    for idx, fn in [(0,'u16[0]'),(1,'u16[1]'),(2,'u16[2]'),(3,'u16[3]')]:
        print(fn, sorted(set(v[idx] for v in vals)))
    print('byte3==byte7 all:', all(rec(b)[3]==rec(b)[7] for b in bl))
    print('byte2==byte6==0 all:', all(rec(b)[2]==0 and rec(b)[6]==0 for b in bl))
    print('byte0 high:', sorted(set(rec(b)[1] for b in bl)), 'byte4 high:', sorted(set(rec(b)[5] for b in bl)))

print('\nper-block diff mode02 vs template (record bytes positions):')
for i in range(10):
    d=[j for j in range(8) if rec(m2[i])[j]!=rec(tpl[i])[j]]
    print(i, d, rec(m2[i]).hex(' '), '|', rec(tpl[i]).hex(' '))
print('\nper-block diff mode04 vs template:')
for i in range(10):
    d=[j for j in range(8) if rec(m4[i])[j]!=rec(tpl[i])[j]]
    print(i, d, rec(m4[i]).hex(' '), '|', rec(tpl[i]).hex(' '))

print('\nBank03 template r32 (0x0800D23E block0, 0x0800D11E block1-4):')
for i,va in enumerate([0x0800D23E,0x0800D11E,0x0800D11E,0x0800D11E,0x0800D11E]):
    off=va-0x08000000
    b=fw[off:off+288]
    print(i, b[0x100:0x108].hex(' '), struct.unpack('<4H', b[0x100:0x108]))
