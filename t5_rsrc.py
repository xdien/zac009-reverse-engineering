#!/usr/bin/env python3
"""Minimal PE resource/dialog template extractor for DCP680.exe (offline static)."""
import struct, sys

EXE = "/home/xdien/zac-chs-re-ghidra/DCP680.exe"

def load_pe():
    data = open(EXE, "rb").read()
    e_lfanew = struct.unpack_from("<I", data, 0x3c)[0]
    assert data[e_lfanew:e_lfanew+4] == b"PE\0\0"
    coff = e_lfanew + 4
    nsec = struct.unpack_from("<H", data, coff+2)[0]
    optsz = struct.unpack_from("<H", data, coff+16)[0]
    opt = coff + 20
    magic = struct.unpack_from("<H", data, opt)[0]
    ddoff = opt + (96 if magic == 0x10b else 112)
    rs_rva, rs_sz = struct.unpack_from("<II", data, ddoff + 2*8)
    sec = opt + optsz
    secs = []
    for i in range(nsec):
        o = sec + i*40
        vsz, va, rsz, roff = struct.unpack_from("<IIII", data, o+8)
        secs.append((va, max(vsz, rsz), roff))
    return data, rs_rva, rs_sz, secs

def rva2off(rva, secs):
    for va, sz, roff in secs:
        if va <= rva < va + sz:
            return roff + (rva - va)
    return None

def read_u16str(data, off):
    out = []
    while True:
        c = struct.unpack_from("<H", data, off)[0]
        off += 2
        if c == 0:
            break
        out.append(chr(c))
    return "".join(out), off

def res_entries(data, base, off):
    if off is None:
        return []
    n_named, n_id = struct.unpack_from("<HH", data, base + off + 12)
    out = []
    for i in range(n_named + n_id):
        eo = base + off + 16 + i*8
        namei, offi = struct.unpack_from("<II", data, eo)
        if namei & 0x80000000:
            so = base + (namei & 0x7fffffff)
            ln = struct.unpack_from("<H", data, so)[0]
            name = data[so+2:so+2+ln*2].decode("utf-16le", "replace")
        else:
            name = namei
        if offi & 0x80000000:
            out.append((name, None, None, offi & 0x7fffffff))
        else:
            drva = struct.unpack_from("<I", data, base + offi)[0]
            dsz = struct.unpack_from("<I", data, base + offi + 4)[0]
            out.append((name, drva, dsz, None))
    return out

def walk_res_id(data, base, want_type, want_id, secs):
    results = []
    for tname, _, _, toff in res_entries(data, base, 0):
        if tname != want_type:
            continue
        for idname, _, _, ioff in res_entries(data, base, toff):
            if idname != want_id:
                continue
            for lname, drva, dsz, _ in res_entries(data, base, ioff):
                fo = rva2off(drva, secs)
                if fo is not None:
                    results.append((lname, data[fo:fo+dsz]))
    return results

def parse_dialog(b):
    off = 0
    ver, sig = struct.unpack_from("<HH", b, 0)
    if ver == 1 and sig == 0xffff:
        off = 4
        helpid, exstyle, style = struct.unpack_from("<III", b, off); off += 12
        cdit = struct.unpack_from("<H", b, off)[0]; off += 2
        x, y, cx, cy = struct.unpack_from("<hhhh", b, off); off += 8
        is_ext = True
    else:
        style, exstyle = struct.unpack_from("<II", b, off); off += 8
        cdit = struct.unpack_from("<H", b, off)[0]; off += 2
        x, y, cx, cy = struct.unpack_from("<hhhh", b, off); off += 8
        is_ext = False
    def skip_sz_or_ord(off):
        v = struct.unpack_from("<H", b, off)[0]
        if v == 0:
            return off+2, None
        if v == 0xffff:
            return off+4, ("ord", struct.unpack_from("<H", b, off+2)[0])
        s_, o = read_u16str(b, off); return o, s_
    off, menu = skip_sz_or_ord(off)
    off, cls = skip_sz_or_ord(off)
    title, off = read_u16str(b, off)
    font = None
    if is_ext:
        if style & 0x40:
            pts, wgt, ital, charset = struct.unpack_from("<HHBB", b, off); off += 6
            font, off = read_u16str(b, off)
    else:
        if style & 0x40:
            pts = struct.unpack_from("<H", b, off)[0]; off += 2
            font, off = read_u16str(b, off)
    items = []
    for _ in range(cdit):
        off = (off + 3) & ~3
        if is_ext:
            ihelp, iex, ist, ix, iy, icx, icy, iid = struct.unpack_from("<IIIhhhhI", b, off); off += 24
        else:
            ist, iex, ix, iy, icx, icy, iid = struct.unpack_from("<IIhhhhH", b, off); off += 18
        v = struct.unpack_from("<H", b, off)[0]
        if v == 0xffff:
            icls = ("atom", struct.unpack_from("<H", b, off+2)[0]); off += 4
        else:
            icls, off = read_u16str(b, off)
        itext, off = read_u16str(b, off)
        cd = struct.unpack_from("<H", b, off)[0]; off += 2 + cd
        items.append((iid, ist, (ix,iy,icx,icy), icls, itext))
    return {"title": title, "items": items, "cdit": cdit, "style": style,
            "exstyle": exstyle, "is_ext": is_ext, "font": font}

if __name__ == "__main__":
    data, rs_rva, rs_sz, secs = load_pe()
    base = rva2off(rs_rva, secs)
    args = sys.argv[1:]
    if not args or args[0] == "list":
        for tname, _, _, toff in res_entries(data, base, 0):
            if tname == 5:
                for idname, _, _, ioff in res_entries(data, base, toff):
                    for lname, drva, dsz, _ in res_entries(data, base, ioff):
                        fo = rva2off(drva, secs)
                        try:
                            dlg = parse_dialog(data[fo:fo+dsz])
                            print("DIALOG", idname, "lang", lname, "items", dlg["cdit"], "title", repr(dlg["title"]))
                        except Exception as e:
                            print("DIALOG", idname, "ERR", e)
    else:
        for did in args:
            did = int(did, 0)
            for lname, blob in walk_res_id(data, base, 5, did, secs):
                dlg = parse_dialog(blob)
                print("=== DIALOG", did, "title:", repr(dlg["title"]), "items:", dlg["cdit"], "ext:", dlg["is_ext"])
                for iid, ist, rc, icls, itext in dlg["items"]:
                    print("  id=%d cls=%r text=%r rect=%r style=0x%08x" % (iid, icls, itext, rc, ist))
