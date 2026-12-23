
import t5_disasm as d
for v in [0x23aa,0x1608,0x164e,0x2544,0x1e7c,0x1e88,0x1e8c,0x1e84]:
    print("=== imm",hex(v))
    for a,b,t in d.refs_to_imm(v,0x400000,0x520000)[:12]:
        print("  %08x %s"%(a,t))
