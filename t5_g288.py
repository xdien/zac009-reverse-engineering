
import t5_disasm as d
c=d.load()
for a,b,t in c["rows"]:
    if 0x4d4000<=a<0x4d6200 and any(x in t for x in ["81d420","81d421","81d422","81d423","81d424","81d426","81d428","81d429","81d42a","81d430","81d438","81d440","81d442","81d443","1e7c","1e80","1e84","1e88","1e8c"]):
        print("%08x %s"%(a,t))
