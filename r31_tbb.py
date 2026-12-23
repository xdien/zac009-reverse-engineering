from pathlib import Path
fw = Path('input/flash_64k.bin').read_bytes()
# decode TBB at 0800ae0a: Thumb TBB [pc,r0] at halfword addr; pc = addr+4
base = 0x0800ae0a
pc = base + 4
off = pc - 0x08000000
tbl = fw[off:off+16]
print('A2 tbb table bytes:', ' '.join(f'{x:02x}' for x in tbl))
print('targets:', [hex(pc + 2*x) for x in tbl])
# A1 tbb at 0800b1cc
base = 0x0800b1cc
pc = base + 4
off = pc - 0x08000000
tbl = fw[off:off+36]
print('A1 tbb table bytes:', ' '.join(f'{x:02x}' for x in tbl))
print('targets:')
for i,x in enumerate(tbl):
    print(hex(i), hex(pc+2*x))
