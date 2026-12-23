#!/usr/bin/env python3
"""Extract I2C boot transactions around EEPROM offsets 0x390/0x398/0x3a0/0x355."""
import json
tx = json.load(open("i2c-sr-extract/transactions.json"))
print("total tx:", len(tx))
# derive address-pointer writes: tx with rw W and 2 data bytes -> pointer
ptr = None
seq = []
for i, t in enumerate(tx):
    if t.get("rw") == "W" and t.get("data") and len(t["data"]) == 2:
        ptr = (t["data"][0] << 8) | t["data"][1]
        continue
    if t.get("rw") == "R" and t.get("data"):
        seq.append((i, t.get("sample"), ptr, len(t["data"]), t["data"][:24]))

print("reads:", len(seq))
# find reads whose ptr is near 0x390..0x3b0
for i, smp, p, n, d in seq:
    if p is not None and (0x300 <= p <= 0x3b0):
        print("tx#%d sample=%d ptr=0x%04x len=%d data=%s" % (i, smp, p, n, bytes(d).hex()))
