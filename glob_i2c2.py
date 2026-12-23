#!/usr/bin/env python3
import json
tx = json.load(open("i2c-sr-extract/transactions.json"))
ptr = None
for i, t in enumerate(tx):
    d = t.get("data") or []
    if t.get("rw") == "W" and len(d) == 2:
        ptr = (d[0] << 8) | d[1]
        print("tx#%03d s=%7d W ptr=0x%04x" % (i, t["sample"], ptr))
    elif t.get("rw") == "R" and d:
        print("tx#%03d s=%7d R ptr=%s len=%d data=%s" % (i, t["sample"], ("0x%04x" % ptr) if ptr is not None else "?", len(d), bytes(d).hex()))
    elif t.get("rw") == "W":
        print("tx#%03d s=%7d W addr=%s data=%s" % (i, t["sample"], t.get("addr"), bytes(d).hex()))
