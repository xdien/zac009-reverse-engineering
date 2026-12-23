
import t5_disasm as d
for a,n in [(0x4af390,260),(0x4af8e0,90),(0x4af980,60),(0x4af9d0,80),(0x4afa30,70),(0x4afa80,70),(0x4afaf0,90),(0x4afbb0,60),(0x4afbf0,60),(0x4b0540,70),(0x4b0df0,100),(0x4b0e70,100)]:
    print("====",hex(a))
    print(d.fmt(d.disasm(a,n)))
