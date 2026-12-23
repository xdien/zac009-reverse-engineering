
import t5_disasm as d
for a in [0x4015b4,0x40404d,0x401271,0x403b16,0x402932,0x401c67,0x40517d]:
    print(hex(a), "row:", d.row(a))
    print("  next:", d.fmt(d.disasm(a,5)))
