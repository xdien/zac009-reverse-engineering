#!/usr/bin/env python3
"""PE structure + resource dump for CHS DCP680.exe (offline static)."""
import struct, sys, os

PATH = '/home/xdien/zac-chs-re-ghidra/DCP680.exe'
data = open(PATH, 'rb').read()
pe = struct.unpack_from('<I', data, 0x3c)[0]
assert data[pe:pe+4] == b'PE\0\0'
nsec = struct.unpack_from('<H', data, pe+6)[0]
opt_sz = struct.unpack_from('<H', data, pe+20)[0]
opt = pe + 24
magic = struct.unpack_from('<H', data, opt)[0]
print("PE offset 0x%x magic 0x%x sections=%d opt_size=%d" % (pe, magic, nsec, opt_sz))
image_base = struct.unpack_from('<I', data, opt+28)[0]
print("ImageBase=0x%x EntryPoint=0x%x" % (image_base, struct.unpack_from('<I', data, opt+16)[0]))
secs = []
sec_off = opt + opt_sz
for i in range(nsec):
    name = data[sec_off:sec_off+8].rstrip(b'\0').decode('latin1')
    vsize, vaddr, rawsize, rawptr = struct.unpack_from('<IIII', data, sec_off+8)
    chars = struct.unpack_from('<I', data, sec_off+36)[0]
    print("  sec %-8s va=0x%08x vsz=0x%08x raw=0x%08x rsz=0x%08x chars=0x%x" % (name, image_base+vaddr, vsize, rawptr, rawsize, chars))
    secs.append((name, image_base+vaddr, vsize, rawptr, rawsize))
    sec_off += 40

def va2off(va):
    for nm, sva, vsz, rp, rsz in secs:
        if sva <= va < sva + max(vsz, rsz):
            return rp + (va - sva)
    return None

# data directories
dd_off = opt + 96
dirs = []
for i in range(16):
    rva, sz = struct.unpack_from('<II', data, dd_off + i*8)
    dirs.append((rva, sz))
print("\n=== data dirs (nonzero) ===")
names = ['EXPORT','IMPORT','RESOURCE','EXCEPTION','SECURITY','BASERELOC','DEBUG','ARCHITECTURE','GLOBALPTR','TLS','LOAD_CONFIG','BOUND_IMPORT','IAT','DELAY_IMPORT','CLR','RESERVED']
for i,(rva,sz) in enumerate(dirs):
    if rva or sz:
        print("  %-12s rva=0x%x size=0x%x" % (names[i], rva, sz))

# imports
imp_rva, imp_sz = dirs[1]
print("\n=== imports ===")
off = va2off(image_base + imp_rva)
if off:
    while True:
        oft, ts, fwd, name_rva, ft = struct.unpack_from('<IIIII', data, off)
        if name_rva == 0:
            break
        dll = data[va2off(image_base+name_rva):].split(b'\0')[0].decode('latin1')
        funcs = []
        thunk_off = va2off(image_base + (oft or ft))
        k = 0
        while True:
            val = struct.unpack_from('<I', data, thunk_off + k*4)[0]
            if val == 0:
                break
            if val & 0x80000000:
                funcs.append("ord#%d" % (val & 0xffff))
            else:
                noff = va2off(image_base + val)
                fn = data[noff+2:].split(b'\0')[0].decode('latin1')
                funcs.append(fn)
            k += 1
        print("  %s (%d): %s" % (dll, len(funcs), ", ".join(funcs)))
        off += 20

# debug dir
dbg_rva, dbg_sz = dirs[6]
print("\n=== debug entries ===")
if dbg_rva:
    off = va2off(image_base + dbg_rva)
    n = dbg_sz // 28
    for i in range(n):
        chars, ts, maj, minv, typ, sz, addr, ptr = struct.unpack_from('<IIHHIIII', data, off + i*28)
        d = data[ptr:ptr+sz]
        print("  type=%d size=%d: %s" % (typ, sz, d[:120].decode('latin1', 'replace')))

# resource tree
res_rva, res_sz = dirs[2]
print("\n=== resources ===")
if res_rva:
    base = va2off(image_base + res_rva)
    def rd_name(off):
        c = struct.unpack_from('<H', data, off)[0]
        if c & 0x8000:
            noff = base + (c & 0x7fff)
            n = struct.unpack_from('<H', data, noff)[0]
            s = data[noff+2:noff+2+2*n].decode('utf-16le', 'replace')
            return s, off+2
        else:
            return '#%d' % c, off+2
    def walk(off, path, depth=0):
        if depth > 3: return
        n_named, n_id = struct.unpack_from('<HH', data, off+12)
        ent = off + 16
        for i in range(n_named + n_id):
            nm_off = ent + i*8
            name_v, data_v = struct.unpack_from('<II', data, nm_off)
            if name_v & 0x80000000:
                s, _ = rd_name(base + (name_v & 0x7fffffff))
                nm = s
            else:
                nm = '#%d' % name_v
            if data_v & 0x80000000:
                yield from walk(base + (data_v & 0x7fffffff), path + [nm], depth+1)
            else:
                # leaf: data entry
                doff = base + data_v
                drva, dsz, cp, resv = struct.unpack_from('<IIII', data, doff)
                dptr = va2off(image_base + drva)
                yield (path + [nm], drva, dsz, dptr)
        # end
    rs = list(walk(base, []))
    from collections import Counter
    types = Counter(tuple(p[0]) for p in rs)
    print("  resource count:", len(rs))
    print("  types:", dict(types))

    # parse dialogs (type 5)
    def parse_dlg(d, baseoff):
        # DLGTEMPLATE
        style, exstyle, cdit, x, y, cx, cy = struct.unpack_from('<IIHHHHH', d, 0)
        p = 18
        for _ in range(2):
            if struct.unpack_from('<H', d, p)[0] == 0xffff:
                p += 4
            elif struct.unpack_from('<H', d, p)[0] == 0:
                p += 2
            else:
                while struct.unpack_from('<H', d, p)[0] != 0:
                    p += 2
                p += 2
        # titles
        def getsz(p):
            if struct.unpack_from('<H', d, p)[0] == 0:
                return '', p+2
            chars = []
            while True:
                c = struct.unpack_from('<H', d, p)[0]
                p += 2
                if c == 0: break
                chars.append(chr(c))
            return ''.join(chars), p
        title, p = getsz(p)
        if struct.unpack_from('<H', d, p)[0] == 0xffff:
            p += 4
        menu = struct.unpack_from('<H', d, p)[0]
        p += 2
        # 4-byte align
        p = (p + 3) & ~3
        # if DIALOGEX, style has DS_SHELLFONT / signature
        dlgx = (exstyle & 0x00010000) != 0
        if dlgx:
            helptopic, extstyle = struct.unpack_from('<IH', d, p); p += 8
            p = (p + 3) & ~3
            fontname, p = getsz(p)
            p += 2
        else:
            fontname, p = getsz(p)
            p += 2
        items = []
        for i in range(cdit):
            p = (p + 3) & ~3
            if dlgx:
                hlp, exst, st, x, y, cx, cy, cid = struct.unpack_from('<IIIhhhhI', d, p)
                p += 24
            else:
                st, exst, x, y, cx, cy, cid = struct.unpack_from('<IIhhhhI', d, p)
                p += 18
            cls, p = getsz(p)
            txt, p = getsz(p)
            extra = struct.unpack_from('<H', d, p)[0]
            p += 2
            if extra:
                p += extra
            items.append((cid, cls, txt, st, x, y, cx, cy))
        return title, style, exstyle, items

    dlgs = []
    for p, drva, dsz, dptr in rs:
        if p[0] == '#5':
            d = data[dptr:dptr+dsz]
            try:
                title, style, exstyle, items = parse_dlg(d, dptr)
                dlgs.append((int(p[1].lstrip('#')), title, items))
            except Exception as e:
                print("  dlg parse fail", p, e)
    print("\n=== dialogs (%d) ===" % len(dlgs))
    for did, title, items in dlgs:
        if len(title) > 0 or len(items) > 0:
            print("DIALOG id=%d title=%r n=%d" % (did, title, len(items)))
            for it in items:
                cid, cls, txt, st, x, y, cx, cy = it
                if txt or cls in ('Button','Edit','ComboBox','Static','SysListView32') or True:
                    print("    cid=%d cls=%r txt=%r" % (cid, cls, txt))
    # strings: list interesting UI strings from resource? skip

print("\n=== key strings (search exe) ===")
needles = [b'Level_Delay_Dlg', b'ThresholdDlg', b'Threshold', b'Attach', b'Release', b'POL', b'Mute',
           b'Gain', b'Delay', b'EQ', b'HPF', b'LPF', b'Oct', b'Slope', b'Compressor', b'Q']
for n in needles:
    hits = []
    s = 0
    while True:
        i = data.find(n, s)
        if i < 0: break
        hits.append(i)
        s = i + 1
        if len(hits) > 20: break
    print("  %-18s %d hits (first offsets: %s)" % (n.decode(), len(hits), [hex(h) for h in hits[:8]]))
