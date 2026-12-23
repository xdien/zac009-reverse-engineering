
import t5_disasm as d, re
c=d.load(); addrs=c["addrs"]; rows=c["rows"]
def calls(start, maxn=2000):
    i=0
    # find exact start
    import bisect
    i=bisect.bisect_left(addrs,start)
    out=[]
    seen=set()
    for k in range(i, min(i+maxn, len(rows))):
        a,b,t = rows[k]
        if k>i and a in seen: break
        if re.match(r"(push|pop|mov|lea|add|sub|cmp|test|call|jmp|j[a-z]+|ret|int3|and|or|xor|shl|sar|imul|idiv|cdq|set|movzx|movsx|inc|dec|neg|not|xchg|nop|fld|fst|fild|fist|fmul|fdiv|fadd|fsub|fcomp|fnst|fldz|fld1|fchs|fabs|fwait|wait|rep|stos|movs|scas|cmps|lock)", t):
            pass
        if k>i and b=="cc":
            break
        m=re.match(r"call\s+0x([0-9a-f]+)", t)
        if m: out.append(("call", int(m.group(1),16), a))
        m=re.match(r"push\s+0x([0-9a-f]+)", t)
        if m: out.append(("push", int(m.group(1),16), a))
        if b.startswith("e9") or b.startswith("eb"):
            pass
    return out
for start in [0x43a500,0x43a910,0x43ac80,0x43b5b0,0x43b8c0,0x43be40,0x43c2e0,0x43c790,0x4ae050]:
    print("=== handler", hex(start))
    for kind,val,a in calls(start):
        if kind=="call":
            tgt=d.thunk_target(val)
            print("  %08x call 0x%x -> %s" % (a,val, hex(tgt) if isinstance(tgt,int) else tgt))
        else:
            if val>0x1000: print("  %08x push 0x%x" % (a,val))
