import struct
b=open('input/flash_64k.bin','rb').read()
for va in [0x080079c4]:
    print(hex(va), hex(struct.unpack('<I', b[va-0x08000000:va-0x08000000+4])[0]))
