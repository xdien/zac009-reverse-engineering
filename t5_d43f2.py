
import t5_disasm as d
r0=d.disasm(0x43f8ef,60); print(d.fmt(r0))
print("---")
print(d.fmt(d.disasm(0x43f937,120)))
