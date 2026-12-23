import re, struct, sys
fw = open('input/flash_64k.bin', 'rb').read()
base = 0x08000000

def u32(va):
    return struct.unpack('<I', fw[va-base:va-base+4])[0]

names = set()
for f in sys.argv[1:]:
    names |= set(re.findall(r'\bDAT_[0-9a-fA-F]{8}\b', open(f).read()))
for n in sorted(names):
    a = int(n[4:], 16)
    if base <= a < base + len(fw):
        try:
            print(n, '->', hex(u32(a)))
        except Exception as e:
            print(n, 'ERR', e)
