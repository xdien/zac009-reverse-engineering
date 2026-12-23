#!/usr/bin/env python3
"""Dump DCP680 PE dialogs (RT_DIALOG) and their controls; save raw + parsed."""
import struct, json

PATH = '/home/xdien/zac-chs-re-ghidra/DCP680.exe'
d = open(PATH, 'rb').read()
# section map from dcp_pe output
SECS = [('.text',0x401000,0x3baf20,0x1000,0x3bb000),
        ('.rdata',0x7bc000,0x45102,0x3bc000,0x46000),
        ('.data',0x802000,0x2b0e8,0x402000,0x1b000),
        ('.idata',0x82e000,0x6d20,0x41d000,0x7000),
        ('.rsrc',0x835000,0x214ffb6,0x424000,0x2150000),
        ('.reloc',0x2985000,0x39aee,0x2574000,0x3a000)]
def va2off(va):
    for nm, sva, vsz, rp, rsz in SECS:
        if sva <= va < sva + max(vsz, rsz):
            return rp + (va - sva)
    raise ValueError(hex(va))
RSRC_BASE = 0x424000
IMAGE_BASE = 0x400000

def rd_resource_string(off):
    c = struct.unpack_from('<H', d, off)[0]
    if c & 0x8000:
        noff = RSRC_BASE + (c & 0x7fff)
        n = struct.unpack_from('<H', d, noff)[0]
        return d[noff+2:noff+2+2*n].decode('utf-16le','replace')
    return None

def iter_tree(off, path=()):
    nn, ni = struct.unpack_from('<HH', d, off+12)
    for i in range(nn+ni):
        nmv, dv = struct.unpack_from('<II', d, off+16+i*8)
        if nmv & 0x80000000:
            nm = rd_resource_string(RSRC_BASE + (nmv & 0x7fffffff))
        else:
            nm = nmv
        if dv & 0x80000000:
            yield from iter_tree(RSRC_BASE + (dv & 0x7fffffff), path + (nm,))
        else:
            doff = RSRC_BASE + dv
            drva, dsz, cp, res = struct.unpack_from('<IIII', d, doff)
            foff = va2off(IMAGE_BASE + drva)
            yield (path + (nm,), IMAGE_BASE + drva, foff, dsz, cp)

res = list(iter_tree(RSRC_BASE))
types = {}
for p, va, fo, sz, cp in res:
    t = p[0]
    types.setdefault(t, []).append((p, va, fo, sz))
print("resource types:", {k: len(v) for k, v in sorted(types.items(), key=lambda x: str(x[0]))})

def align4(x): return (x + 3) & ~3

def read_sz_or_ord(buf, p):
    """Read sz_ord: if first WORD is 0x0000 -> empty, if 0xffff -> ordinal (word follows), else UTF-16 string."""
    w = struct.unpack_from('<H', buf, p)[0]
    if w == 0:
        return ('', p+2)
    if w == 0xffff:
        return ('ORD:%d' % struct.unpack_from('<H', buf, p+2)[0], p+4)
    chars = []
    while True:
        w = struct.unpack_from('<H', buf, p)[0]; p += 2
        if w == 0: break
        chars.append(chr(w))
    return (''.join(chars), p)

def parse_dialog(buf):
    # detect DLGTEMPLATEEX: first WORD == 1 and second == 0xFFFF? Actually spec: dlgVer=1, signature=0xFFFF
    w0, w1 = struct.unpack_from('<HH', buf, 0)
    ex = (w0 == 1 and w1 == 0xFFFF)
    if ex:
        dlgVer, sig, helpID, exStyle, style, cdit, x, y, cx, cy = struct.unpack_from('<HHIIIHhhhh', buf, 0)
        p = 26
    else:
        style, exStyle, cdit, x, y, cx, cy = struct.unpack_from('<IIHhhhh', buf, 0)
        helpID = 0
        p = 18
    menu, p = read_sz_or_ord(buf, p)
    cls, p = read_sz_or_ord(buf, p)
    title, p = read_sz_or_ord(buf, p)
    if ex:
        if cdit > 0:
            pts, wt, it, cs = struct.unpack_from('<HHBB', buf, p); p += 6
        font, p = read_sz_or_ord(buf, p)
    else:
        if style & 0x40:
            pts = struct.unpack_from('<H', buf, p)[0]; p += 2
            font, p = read_sz_or_ord(buf, p)
        else:
            font = ''
    items = []
    for i in range(cdit):
        p = align4(p)
        if ex:
            i_help, i_ex, i_st, ix, iy, icx, icy, cid = struct.unpack_from('<IIIhhhhI', buf, p); p += 24
        else:
            i_st, i_ex, ix, iy, icx, icy, cid = struct.unpack_from('<IIhhhhH', buf, p); p += 18
            i_help = 0
        icls, p = read_sz_or_ord(buf, p)
        itxt, p = read_sz_or_ord(buf, p)
        extra = struct.unpack_from('<H', buf, p)[0]; p += 2 + extra
        items.append({'id': cid, 'cls': icls, 'text': itxt, 'style': i_st, 'exstyle': i_ex,
                      'x': ix, 'y': iy, 'cx': icx, 'cy': icy})
    return {'ex': ex, 'style': style, 'exstyle': exStyle, 'title': title, 'menu': menu,
            'class': cls, 'font': font, 'items': items, 'cdit': cdit}

dlgs = {}
dlg_res = types.get(5, [])
print("\ndialog resource entries:", len(dlg_res))
for p, va, fo, sz in dlg_res:
    did = p[1]
    buf = d[fo:fo+sz]
    try:
        dlg = parse_dialog(buf)
        dlg['id'] = did
        dlg['size'] = sz
        dlg['raw_off'] = fo
        dlg['va'] = va
        dlgs[did] = dlg
        print("DID=%s sz=%d ex=%s cdit=%d title=%r items=%d" % (
            did, sz, dlg['ex'], dlg['cdit'], dlg['title'], len(dlg['items'])))
    except Exception as e:
        print("DID=%s parse fail: %s head=%s" % (did, e, buf[:32].hex()))

json.dump(dlgs, open('/home/xdien/.hermes/cache/scratch/zac009/dcp_dialogs.json','w'), indent=1, ensure_ascii=False)
print("\n=== interesting controls ===")
keys = ['delay','pol','mute','gain','q','hpf','lpf','oct','type','slope','threshold','attach','attack','release','eq','freq','comp','lim']
for did in sorted(dlgs, key=str):
    dlg = dlgs[did]
    hits = []
    for it in dlg['items']:
        t = (it['text'] or '') + ' ' + str(it['cls'])
        if any(k in t.lower() for k in keys):
            hits.append(it)
    if hits:
        print("\nDIALOG %s %r (%d items)" % (did, dlg['title'], len(dlg['items'])))
        for it in hits:
            print("  id=%s cls=%r text=%r style=0x%x rect=(%d,%d,%d,%d)" % (
                it['id'], it['cls'], it['text'], it['style'], it['x'], it['y'], it['cx'], it['cy']))
