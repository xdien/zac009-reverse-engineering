import struct, json
from pathlib import Path

def blocks(path, size=296, n=10):
    b = Path(path).read_bytes()
    return [b[i*size:(i+1)*size] for i in range(n)]

m2 = blocks('python-zac009/export-01/bank-04.bin')
m4 = blocks('preset-mode4/bank-04.bin')
fw = Path('input/flash_64k.bin').read_bytes()
tpl = [fw[0x0800C58E - 0x08000000 + i*0x128 : 0x0800C58E - 0x08000000 + (i+1)*0x128] for i in range(10)]
# backup raw: manifest payload blocks are in raw.bin? Better parse manifest payload_bytes
man = json.load(open('backup-20261222-203654/manifest.json'))
bk = []
for i in range(10):
    q = man['queries'][f'bank_04_block_{i}']
    fr = q['frames'][0]
    h = fr['payload_hex'].replace(' ', '')
    bk.append(bytes.fromhex(h))
print('block sizes', [len(x) for x in m2[:1]], [len(x) for x in bk[:1]], [len(x) for x in tpl[:1]])

print('r31 table: blk | mode02 | mode04 | template | backup')
for i in range(10):
    print(i, m2[i][0xF8:0x100].hex(' '), '|', m4[i][0xF8:0x100].hex(' '), '|', tpl[i][0xF8:0x100].hex(' '), '|', bk[i][0xF8:0x100].hex(' '))
print()
print('compare export-01 vs backup:')
for i in range(10):
    print(i, 'same' if m2[i]==bk[i] else f'diff {sum(a!=b for a,b in zip(m2[i],bk[i]))}')
print()
print('block0 mode04 records 0..36 as hex:')
for r in range(37):
    print(f'r{r:02d} @{r*8:03x}:', m4[0][r*8:r*8+8].hex(' '))
print()
print('r31 all modes/template fields:')
for name, bl in [('m02', m2), ('m04', m4), ('tpl', tpl)]:
    for i, b in enumerate(bl):
        x = b[0xF8:0x100]
        print(name, i, 'b0', x[0], 'b1', x[1], 'u16_2', struct.unpack('<H', x[2:4])[0], 'u16_4', struct.unpack('<H', x[4:6])[0], 'b6', x[6], 'b7', x[7])
