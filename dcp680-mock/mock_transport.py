#!/usr/bin/env python3
"""Local mock peer for CHS/ZAC offline observation. No real hardware access.

Modes:
  --mode zac-dsp     reply to ZAC MCU->DSP USART2 frames (5A 5A 5A EE ... AA)
                     with 7F 7F 7F + 17-byte payload ending status,5A.
  --mode dcp680-com  parse/log DCP680 host frames (68 68 68 EE ... AA);
                     optional reply from --canned-reply <hexfile> (one hex frame per line)
                     or --echo-dcp (generic mirror; protocol NOT verified).
  --mode raw         echo/log raw bytes only.

Creates a PTY pair (no socat needed). Prints the slave path; a symlink is also created.
All received bytes are logged as hex lines to --log <path>. Offline only: the PTY has
no connection to any physical serial port or USB device.
"""
import os, sys, pty, threading, time, argparse, select, binascii

def frame_zac_reply(status=0x00):
    p = bytearray(17)
    p[15] = status & 0xFF
    p[16] = 0x5A
    return bytes([0x7F, 0x7F, 0x7F]) + bytes(p)

def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('--mode', choices=['zac-dsp', 'dcp680-com', 'raw'], default='zac-dsp')
    ap.add_argument('--log', default=None)
    ap.add_argument('--status', type=lambda x: int(x, 0), default=0x00)
    ap.add_argument('--reply-dcp', action='store_true', help='send generic DCP680 mirror (unverified)')
    ap.add_argument('--canned-reply', default=None, help='file with hex frames, one per line')
    ap.add_argument('--selftest', action='store_true')
    args = ap.parse_args()
    logf = open(args.log, 'a', buffering=1) if args.log else sys.stdout

    def log(msg):
        logf.write(msg + "\n")
        logf.flush()

    if args.selftest:
        # pure unit test of the ZAC response builder
        r = frame_zac_reply(0x20)
        assert r[:3] == b'\x7f\x7f\x7f' and len(r) == 20 and r[-1] == 0x5A and r[-2] == 0x20
        print("mock selftest PASS; zac reply =", r.hex(' '))
        return 0

    master, slave_fd = pty.openpty()
    slave = os.ttyname(slave_fd)
    os.system('stty -F %s raw -echo 2>/dev/null' % slave)
    try:
        os.unlink('dcp680_tty')
    except FileNotFoundError:
        pass
    try:
        os.symlink(slave, 'dcp680_tty')
    except OSError:
        pass
    print("PTY slave: %s (symlink ./dcp680_tty). Mode=%s. Ctrl-C to stop." % (slave, args.mode), flush=True)
    log("MOCK_START mode=%s slave=%s" % (args.mode, slave))

    canned = []
    if args.canned_reply:
        for line in open(args.canned_reply):
            line = line.strip()
            if line:
                canned.append(bytes.fromhex(line.replace(' ', '')))
    ci = 0
    buf = bytearray()
    last_activity = time.time()
    while True:
        r, _, _ = select.select([master], [], [], 0.5)
        if not r:
            if time.time() - last_activity > 3600:
                break
            continue
        try:
            chunk = os.read(master, 4096)
        except OSError:
            break
        if not chunk:
            break
        last_activity = time.time()
        log("RX " + chunk.hex(' '))
        buf += chunk
        # frame detection
        if args.mode == 'zac-dsp':
            idx = buf.find(b'\x5a\x5a\x5a\xee')
            while idx >= 0 and len(buf) - idx >= 24:
                fr = bytes(buf[idx:idx+24])
                log("ZAC_REQ " + fr.hex(' '))
                rep = frame_zac_reply(args.status)
                os.write(master, rep)
                log("ZAC_REPLY " + rep.hex(' '))
                del buf[:idx+24]
                idx = buf.find(b'\x5a\x5a\x5a\xee')
        elif args.mode == 'dcp680-com':
            idx = buf.find(b'\x68\x68\x68\xee')
            while idx >= 0:
                e = buf.find(b'\xaa', idx + 4)
                if e < 0:
                    break
                fr = bytes(buf[idx:e+1])
                log("DCP_REQ " + fr.hex(' '))
                if canned:
                    rep = canned[ci % len(canned)]; ci += 1
                    os.write(master, rep)
                    log("DCP_REPLY_CANNED " + rep.hex(' '))
                elif args.reply_dcp:
                    # generic mirror: sync + 53 + body bytes 5..11 + 08 + 8 zero + AA
                    body = fr[5:12] if len(fr) >= 12 else b'\x00'*7
                    rep = b'\x68\x68\x68\xee\x53' + body[:7].ljust(7, b'\x00') + b'\x08' + b'\x00'*8 + b'\xaa'
                    os.write(master, rep)
                    log("DCP_REPLY_GENERIC " + rep.hex(' '))
                if len(buf) > (e+1):
                    del buf[:e+1]
                else:
                    buf.clear()
                idx = buf.find(b'\x68\x68\x68\xee')
        if len(buf) > 65536:
            del buf[:-1024]
    return 0

if __name__ == '__main__':
    sys.exit(main())
