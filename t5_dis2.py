
import t5_disasm as d
for a,n in [(0x43aff0,20),(0x43ac80,20),(0x43ad70,12),(0x43b5b0,20),(0x43a500,20),(0x43a420,12),(0x43a450,20)]:
    print(hex(a)); print(d.fmt(d.disasm(a,n)))
