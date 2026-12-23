#!/usr/bin/env python3
"""Offline self-test for mock_transport.py over a local PTY (no hardware)."""
import subprocess, sys, time, os, re, select, struct
base='/home/xdien/.hermes/cache/scratch/zac009'
p=subprocess.Popen([sys.executable, base+'/mock_transport.py','--mode','zac-dsp',
                    '--log', base+'/mock_test.log'], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
line=p.stdout.readline().strip()
print("mock says:", line)
m=re.search(r'(/dev/pts/\d+)', line)
if not m:
    p.kill(); print("FAIL no pty"); sys.exit(1)
slave=m.group(1)
fd=os.open(slave, os.O_RDWR | os.O_NOCTTY)
# build a plausible ZAC MCU->DSP request (24 bytes)
req = bytes([0x5A,0x5A,0x5A,0xEE,0x51,0x01,0x03,0x04,0x00,0x1F,0x00,0x08,0,0,0,0,0,0,0,0,0,0,0,0xAA])
os.write(fd, req)
r,_,_=select.select([fd],[],[],2.0)
if not r:
    print("FAIL no reply"); p.kill(); sys.exit(1)
rep=os.read(fd,64)
print("reply:", rep.hex(' '))
assert rep[:3]==b'\x7f\x7f\x7f' and len(rep)==20 and rep[-1]==0x5A, rep
os.close(fd)
p.terminate(); p.wait(timeout=3)
print("mock PTY test PASS")
print("log:", open(base+'/mock_test.log').read())
