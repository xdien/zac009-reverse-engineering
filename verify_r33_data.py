import hashlib
from functools import reduce
from operator import xor

fw = open('input/flash_64k.bin', 'rb').read()
fwb = 0x08000000
tpl_ptrs = [0x0800C58E, 0x0800C6B6, 0x0800C7DE, 0x0800C906, 0x0800CA2E,
            0x0800CB56, 0x0800CC7E, 0x0800CDA6, 0x0800CECE, 0x0800CFF6]

def load(p):
    d = open(p, 'rb').read()
    assert len(d) == 2960, (p, len(d))
    return d

mode02 = load('python-zac009/export-01/bank-04.bin')
mode04 = load('/tmp/preset-mode4/bank-04.bin')
print('mode02 sha256', hashlib.sha256(mode02).hexdigest())
print('mode04 sha256', hashlib.sha256(mode04).hexdigest())

tpl = b''.join(fw[p - fwb:p - fwb + 296] for p in tpl_ptrs)
print('template blocks', len(tpl) // 296)

def r33(bank, i):
    return bank[i * 296 + 0x108:i * 296 + 0x110]

vals = set()
for name, bank in (('mode02', mode02), ('mode04', mode04), ('template', tpl)):
    print('==', name)
    for i in range(10):
        r = r33(bank, i)
        vals |= set(r)
        print(' H%-2d r33=%s  r34=%s' % (i + 1, r.hex(' '),
              bank[i * 296 + 0x110:i * 296 + 0x118].hex(' ')))
print('distinct r33 byte values:', sorted(vals), [hex(v) for v in sorted(vals)])

# Check the r33 offset equality
print('r33 offset = 33*8 =', 33 * 8, hex(33 * 8))

# Build example A1 frame for H1 (block 0), record 0x21, payload = all 0x64
def xor8(bs):
    return reduce(xor, bs, 0)

def build(kind, addr, slot, group, index, selector, payload, echo=b'\0\0'):
    body = bytes([kind, addr, slot, group, index, selector]) + echo + \
           len(payload).to_bytes(2, 'little') + payload
    return bytes([0x77, 0x77, 0x77, 0xEE]) + body + bytes([xor8(body), 0xAA])

f = build(0xA1, 1, 0, 4, 0, 0x21, r33(mode04, 0))
print('example frame:', f.hex(' '))
print('frame len', len(f), 'xor', hex(f[-2]))
rq = build(0xA2, 1, 0, 4, 0, 0x77, b'')
print('read request:', rq.hex(' '))
print('read req xor', hex(rq[-2]), 'check', hex(xor8(rq[4:-2])))
