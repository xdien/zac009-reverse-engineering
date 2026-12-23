from pathlib import Path
fw = Path('input/flash_64k.bin').read_bytes()
# Bank03 template block starts from inspector report 0x0800D23E for i0, 0x0800D11E for i1..4
verbose = True
starts = [0x0800D23E, 0x0800D11E, 0x0800D11E, 0x0800D11E, 0x0800D11E]
for i, va in enumerate(starts):
    off = va - 0x08000000
    b = fw[off:off+288]
    print('bank03 tpl', i, 'r31', b[0xF8:0x100].hex(' '), 'r32', b[0x100:0x108].hex(' '), 'r33', b[0x108:0x110].hex(' '), 'r34', b[0x110:0x118].hex(' '), 'r35', b[0x118:0x120].hex(' '))
# runtime bank03 is all zeros per report
