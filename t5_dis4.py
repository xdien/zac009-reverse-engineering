
import t5_disasm as d
for a,n in [(0x43b8c0,130),(0x43be40,120),(0x43c2e0,120),(0x43c790,120),(0x43a910,100)]:
    print("====",hex(a)); print(d.fmt(d.disasm(a,n)))
