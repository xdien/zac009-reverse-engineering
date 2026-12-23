
import t5_disasm as d
c=d.load()
for a,b,t in c["rows"]:
    if any(s in t for s in ["[eax+0x81daf8]","0x81daf8","0x1e76","0x81daf9","0x81dafa"]):
        if 0x4a0000<=a<0x4c0000: print("%08x %s"%(a,t))
