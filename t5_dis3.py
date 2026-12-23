
import t5_disasm as d
for a,n in [(0x43a500,150),(0x43a910,120),(0x43ac80,120)]:
    print("====",hex(a)); print(d.fmt(d.disasm(a,n)))
