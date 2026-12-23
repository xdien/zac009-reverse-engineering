#!/usr/bin/env python3
"""Offline test runner for usart2-decoder/u2dec.py (no device access)."""
import subprocess, sys, os

here = os.path.dirname(os.path.abspath(__file__))
py = sys.executable
rc = 0

def run(args):
    global rc
    p = subprocess.run([py, os.path.join(here, "u2dec.py")] + args,
                       capture_output=True, text=True)
    print("$ u2dec.py " + " ".join(args))
    print(p.stdout.strip())
    if p.stderr.strip():
        print(p.stderr.strip())
    if p.returncode != 0 or "FAIL" in p.stdout:
        print("  ... rc=%d fail=%s" % (p.returncode, "FAIL" in p.stdout))
        rc = 1
    return p.stdout

out = run(["--self-test"])
if "SELF-TEST PASS" not in out:
    rc = 1

sr = os.path.join(here, "sample-selftest.sr")
if os.path.exists(sr):
    o = run(["--sr", sr, "--baud", "57600"])
    if "Bank04" not in o or "xor=03 OK" not in o or "marker=0x5A OK" not in o:
        rc = 1
else:
    print("missing sample-selftest.sr")

raw = os.path.join(here, "sample-selftest.raw")
if os.path.exists(raw):
    o = run(["--raw", raw, "--rate", "1000000", "--baud", "57600"])
    if "Bank04" not in o:
        rc = 1
else:
    print("missing sample-selftest.raw")

print("ALL PASS" if rc == 0 else "TESTS FAILED")
sys.exit(rc)
