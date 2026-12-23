#!/usr/bin/env python3
"""Print listing rows in an address range or matching a regex (read-only)."""
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent
LST = ROOT / "verified-run/evidence/listing.tsv"


def load():
    rows = []
    for line in LST.read_text(errors="replace").splitlines():
        p = line.split("\t")
        if len(p) >= 3:
            rows.append(p)
    return rows


def main():
    if len(sys.argv) < 2:
        print("usage: eq_listing.py ADDR_HEX [ADDR_HEX] | /REGEX/ [max]")
        return
    rows = load()
    arg = sys.argv[1]
    if arg.startswith("/"):
        pat = re.compile(arg.strip("/"))
        maxn = int(sys.argv[2]) if len(sys.argv) > 2 else 200
        n = 0
        for p in rows:
            if pat.search(p[2]) or (len(p) > 3 and pat.search(p[3])):
                print("\t".join(p))
                n += 1
                if n >= maxn:
                    break
        return
    lo = int(arg, 16)
    hi = int(sys.argv[2], 16) if len(sys.argv) > 2 else lo + 0x100
    for p in rows:
        try:
            a = int(p[0], 16)
        except ValueError:
            continue
        if lo <= a < hi:
            print("\t".join(p))


if __name__ == "__main__":
    main()
