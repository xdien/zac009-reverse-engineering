
import t5_disasm as d
print(d.fmt(d.disasm(0x43f8f8,40)))
print("try 43f900", d.fmt(d.disasm(0x43f900,20)))
