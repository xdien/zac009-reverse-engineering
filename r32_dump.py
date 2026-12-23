import struct, json, hashlib
from pathlib import Path

def blocks(path, size=296, n=10):
    b = Path(path).read_bytes()
    return [b[i*size:(i+1)*size] for i in range(n)]

def rd32(va, n=4):
    b = Path('input/flash_64k.bin').read_bytes()
    return b[va-0x08000000:va-0x08000000+n]

m2 = blocks('python-zac009/export-01/bank-04.bin')
m4 = blocks('preset-mode4/bank-04.bin')
fw = Path('input/flash_64k.bin').read_bytes()
tpl = [fw[0x0800C58E - 0x08000000 + i*0x128 : 0x0800C58E - 0x08000000 + (i+1)*0x128] for i in range(10)]

man = json.load(open('backup-20261222-203654/manifest.json'))
bk = []
for i in range(10):
    q = man['queries'][f'bank_04_block_{i}']
    fr = q['frames'][0]
    bk.append(bytes.fromhex(fr['payload_hex'].replace(' ', '')))

print('SHA256:')
for p in ['python-zac009/export-01/bank-04.bin', 'preset-mode4/bank-04.bin', 'input/flash_64k.bin']:
    print(' ', p, hashlib.sha256(Path(p).read_bytes()).hexdigest())

print('\nr32 raw bytes + u16 LE (mode02 / mode04 / template / backup):')
for i in range(10):
    for name, bl in [('m02', m2), ('m04', m4), ('tpl', tpl), ('bak', bk)]:
        x = bl[i][0x100:0x108]
        u = struct.unpack('<4H', x)
        print(f'{name} H{i+1:<>2}: {x.hex(" ")}  u16={u}  bytes={list(x)}')

print('\nexport-01 == backup:')
for i in range(10):
    print(i, m2[i] == bk[i], m2[i][0x100:0x108].hex(), bk[i][0x100:0x108].hex())

print('\ntemplate pointers 0800799c..080079c0:')
for a in range(0x0800799c, 0x080079c4, 4):
    v = struct.unpack('<I', rd32(a, 4))[0]
    print(f'{a:08x} -> {v:08x}')
print('template pointers 08008454..08008478:')
for a in range(0x08008454, 0x0800847c, 4):
    v = struct.unpack('<I', rd32(a, 4))[0]
    print(f'{a:08x} -> {v:08x}')

print('\nkey literals:')
for a in [0x0800b5b0, 0x08008450, 0x080099fc, 0x0800a5f4, 0x0800ad2c, 0x0800adf4,
          0x0800ac38, 0x080077fc, 0x08008430, 0x08008434, 0x08008438]:
    v = struct.unpack('<I', rd32(a, 4))[0]
    print(f'{a:08x} -> {v:08x}')

print('\nBank03 template r32 (different layout check):')
for i in range(5):
    off = 0x0800C300  # placeholder search later
# print template blocks first 8 records bank03 not needed here
