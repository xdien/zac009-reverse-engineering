import re

rows = []
for line in open('verified-run/evidence/listing.tsv'):
    p = line.rstrip('\n').split('\t')
    if len(p) >= 4:
        rows.append(p)

# r32 offsets for blocks 0..9: 0x100 + i*0x128
def offs():
    s = {}
    for i in range(10):
        for d in range(8):
            s[0x100 + i*0x128 + d] = (i, d)
    return s

omap = offs()
hits = []
for p in rows:
    ins = p[2]
    for m in re.finditer(r'#(?:0x)?([0-9a-fA-F]+)', ins):
        try:
            v = int(m.group(1), 16) if m.group(1).lower().startswith(('0x',)) or 'x' in m.group(0).lower() else int(m.group(1), 0)
        except Exception:
            continue
        if v in omap:
            i, d = omap[v]
            hits.append((p[0], p[1], ins, i, d, hex(v)))

print("HITS block-offset constants (i,d):", len(hits))
for h in hits:
    print(h)

# Also scan for plain displacement 0x100..0x107 in brackets (any block, dynamic base)
print("\nBRACKET #0x100..0x107:")
b = []
for p in rows:
    ins = p[2]
    for m in re.finditer(r'\[[^\]]*#0x(10[0-7])\b', ins):
        b.append((p[0], p[1], ins))
for x in b:
    print(x)
print("count", len(b))

# scan for #0x100 .. 0x107 anywhere
print("\nANY #0x100..0x107 (non-bracket too):")
c = []
for p in rows:
    ins = p[2]
    for m in re.finditer(r'#0x(10[0-7])\b', ins):
        c.append((p[0], p[1], ins))
for x in c:
    print(x)
print("count", len(c))

# references column mentions of absolute addresses 0x20000ea6..0x20000ead
print("\nREFS to RAM r32 abs addresses:")
absmap = {0x20000DA6 + 0x100 + i*0x128 + d: (i, d) for i in range(10) for d in range(8)}
r = []
for p in rows:
    ref = p[3] if len(p) > 3 else ''
    for a, (i, d) in absmap.items():
        if f'{a:08x}' in ref.lower() or f'{a:08x}' in p[2].lower():
            r.append((p[0], p[1], p[2], p[3], i, d, hex(a)))
print("count", len(r))
for x in r:
    print(x)
