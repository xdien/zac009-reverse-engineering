#!/usr/bin/env python3
import json
tx = json.load(open("i2c-sr-extract/transactions.json"))
for i in range(140, len(tx)):
    t = tx[i]
    d = t.get("data") or []
    print(i, t.get("sample"), t.get("addr"), t.get("rw"), "len=%d" % len(d), bytes(d).hex()[:80], "rep=" + str(t.get("repeated")), "stop=" + str(t.get("stop")))
