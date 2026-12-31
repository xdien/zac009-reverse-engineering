#!/usr/bin/env python3
"""
u2dec.py — offline protocol decoder for ZAC-009 USART2 (STM32 <-> DSP peer)
and optionally USART1 panel link.

No device I/O. Reads captured logic-analyzer data:
  * .sr  (sigrok zip: metadata + logic-1-* raw sample files)   [--sr FILE]
  * raw sample file (1 byte per sample, bit0 = channel 0)       [--raw FILE --rate HZ]
  * text CSV: lines "sample,value" or just 0/1 per line         [--csv FILE --rate HZ]

UART: 8N1 by default; baud default 57600 (verified from firmware: USART1/2/3
cfg baud=0xE100=57600; BRR computed at runtime: USART1 PCLK2=72MHz -> 0x04E2,
USART2/3 PCLK1=36MHz -> 0x0271. Do NOT use 0x04E2 for USART2: at 36MHz that
would be 28800 baud. See ../baud-usart2-audit.md).

Frame formats (from static firmware analysis, MLPH-EV1.03):
  USART2 MCU->DSP (24 bytes):
    5A 5A 5A EE | 51 01 03 grp p2 p3 flag 08 d0..d7 p2 p3 xor AA
    xor = XOR of bytes [4:22]  (0x51 0x01 0x03 grp p2 p3 flag 08 d0..d7 p2 p3)
  USART2 DSP->MCU (20 bytes, per USART2 IRQ collector):
    7F 7F 7F | 17 payload bytes, last byte == 5A
    payload[14],[15],[16] are consumed by the MCU (status byte at [15]);
    payload[16] must be 5A for peer-ready flag.
  USART1 panel (55 55 55 DD sync):
    request : 55 55 55 DD | A1/A2 sub p1 p2 p3 xor A5  (7 bytes, xor=bytes[0..4])
    response: 55 55 55 DD | len ... data ... xor A5
"""
import argparse, os, struct, sys, zipfile

# ----------------------------------------------------------------------------
# sample sources
# ----------------------------------------------------------------------------
class Signal:
    """1-bit-per-sample signal extracted from a capture."""
    def __init__(self, bits, rate, name=""):
        self.bits = bits          # bytes/bytearray with values 0/1
        self.rate = rate
        self.name = name

    def __len__(self):
        return len(self.bits)

def load_sr(path, channel=0):
    zp = zipfile.ZipFile(path)
    names = zp.namelist()
    meta = zp.read("metadata").decode("utf-8", "replace") if "metadata" in names else ""
    rate = None; unitsize = 1; probes = 0
    for line in meta.splitlines():
        line = line.strip()
        if line.startswith("samplerate="):
            s = line.split("=", 1)[1].strip()
            # e.g. "1 MHz", "500 kHz", "1000000 Hz"
            parts = s.split()
            try:
                v = float(parts[0])
            except ValueError:
                continue
            mul = 1.0
            if len(parts) > 1:
                u = parts[1].lower()
                if u.startswith("k"): mul = 1e3
                elif u.startswith("m"): mul = 1e6
                elif u.startswith("g"): mul = 1e9
            rate = int(v * mul)
        elif line.startswith("unitsize="):
            unitsize = int(line.split("=", 1)[1])
        elif line.startswith("total probes="):
            probes = int(line.split("=", 1)[1])
    if rate is None:
        raise SystemExit("metadata: samplerate not found")
    chunks = sorted([n for n in names if n.startswith("logic-1-")],
                    key=lambda x: int(x.rsplit("-", 1)[1]))
    raw = bytearray()
    for n in chunks:
        raw += zp.read(n)
    if unitsize == 1:
        # C-speed bit extraction: translate byte -> 0/1 (identical result to
        # the per-sample loop it replaces, ~15x faster on 120M-sample captures).
        table = bytes(1 if (b & (1 << channel)) else 0 for b in range(256))
        bits = bytearray(raw.translate(table))
    else:
        bits = bytearray(len(raw) // unitsize)
        byteidx = channel // 8
        bitidx = channel % 8
        for i in range(len(raw) // unitsize):
            b = raw[i * unitsize + byteidx]
            bits[i] = (b >> bitidx) & 1
    return Signal(bits, rate, "sr:%s ch%d" % (os.path.basename(path), channel))

def load_raw(path, rate, channel=0, unitsize=1):
    raw = open(path, "rb").read()
    bits = bytearray(len(raw) // unitsize)
    if unitsize == 1:
        mask = 1 << channel
        for i, b in enumerate(raw):
            bits[i] = 1 if (b & mask) else 0
    else:
        byteidx = channel // 8
        bitidx = channel % 8
        for i in range(len(bits)):
            bits[i] = (raw[i * unitsize + byteidx] >> bitidx) & 1
    return Signal(bits, rate, "raw:%s ch%d" % (os.path.basename(path), channel))

def load_csv(path, rate, channel=0):
    bits = bytearray()
    with open(path) as f:
        for line in f:
            line = line.strip()
            if not line or line.startswith("#"):
                continue
            if line.lower().startswith(("time", "sample", "index")):
                continue
            parts = [p.strip() for p in line.replace(";", ",").split(",")]
            try:
                vals = [float(p) for p in parts if p != ""]
            except ValueError:
                continue
            if not vals:
                continue
            # if two columns: (time, channel value); else single value per sample
            v = vals[channel + 1] if len(vals) > channel + 1 else vals[0]
            bits.append(1 if v else 0)
    return Signal(bits, rate, "csv:%s ch%d" % (os.path.basename(path), channel))

# ----------------------------------------------------------------------------
# UART 8N1 decoder
# ----------------------------------------------------------------------------
def decode_uart(sig, baud, invert=False, lsb_first=True, parity="none", stop_bits=1,
                min_stop=0.5):
    """Return list of dicts: {sample, time, byte, stop_ok}."""
    bits = sig.bits
    n = len(bits)
    spb = sig.rate / float(baud)          # samples per bit (float)
    def level(i):
        if i < 0 or i >= n:
            return 1 if not invert else 0
        return (bits[i] ^ 1) if invert else bits[i]
    out = []
    i = 0
    # find idle level high; start bit = high->low transition.
    # Fast path: on a non-inverted 0/1 bytes buffer, jump straight to the next
    # low sample with bytes.find (C speed) instead of scanning one sample at a
    # time; identical results, ~50x faster on long idle gaps.
    find_low = bits.find if (not invert and hasattr(bits, "find")) else None
    while i < n:
        if find_low is not None:
            i = find_low(b"\x00", i)
            if i < 0:
                break
        elif level(i) == 1:
            i += 1
            continue
        # candidate start bit at i (need previous high or beginning)
        start = i
        t0 = start
        def sample(pos):
            k = int(round(pos))
            if k < 0: k = 0
            if k >= n: k = n - 1
            return level(k)
        # sample data bits at center: start center at 0.5 bit, data i at 1.5+i
        val = 0
        ok = True
        for b in range(8):
            pos = t0 + spb * (1.5 + b)
            bit = sample(pos)
            if lsb_first:
                val |= (bit & 1) << b
            else:
                val |= (bit & 1) << (7 - b)
        # parity
        pbit = None
        if parity in ("even", "odd"):
            pos = t0 + spb * 9.5
            pbit = sample(pos)
            ones = bin(val).count("1")
            want = (ones & 1) if parity == "odd" else ((ones & 1) ^ 1)
            if pbit != want:
                ok = False
            stop_pos = 10.5
        else:
            stop_pos = 9.5
        st = sample(t0 + spb * stop_pos)
        if st != 1:
            ok = False
        out.append({"sample": t0, "time": t0 / float(sig.rate), "byte": val,
                    "stop_ok": ok, "end": t0 + spb * (stop_pos + 0.5 * stop_bits)})
        # advance past stop bit (to middle of stop or beyond)
        i = int(t0 + spb * (stop_pos + 0.5 * stop_bits))
        if i <= t0:
            i = t0 + 1
    return out

# ----------------------------------------------------------------------------
# Frame parsers
# ----------------------------------------------------------------------------
def xor_bytes(bs):
    x = 0
    for b in bs:
        x ^= b
    return x

def parse_frames_usart2(bytes_ev):
    """bytes_ev: list of {'byte','time','sample'}. Returns list of frame dicts."""
    frames = []
    i = 0
    n = len(bytes_ev)
    while i < n:
        b = bytes_ev[i]["byte"]
        # MCU->DSP 5A 5A 5A EE
        if b == 0x5A and i + 3 < n and bytes_ev[i+1]["byte"] == 0x5A and \
           bytes_ev[i+2]["byte"] == 0x5A and bytes_ev[i+3]["byte"] == 0xEE:
            if i + 23 < n:
                raw = bytes(x["byte"] for x in bytes_ev[i:i+24])
                if raw[4] == 0x51 and raw[5] == 0x01 and raw[6] == 0x03 and raw[11] == 0x08 and raw[23] == 0xAA:
                    calc = xor_bytes(raw[4:22])
                    frames.append({
                        "time": bytes_ev[i]["time"], "sample": bytes_ev[i]["sample"],
                        "kind": "USART2_TX", "raw": raw,
                        "group": raw[7], "p2": raw[8], "p3": raw[9], "flag": raw[10],
                        "data": raw[12:20], "tail_p2": raw[20], "tail_p3": raw[21],
                        "xor": raw[22], "calc_xor": calc, "xor_ok": calc == raw[22],
                    })
                    i += 24
                    continue
            frames.append({"time": bytes_ev[i]["time"], "kind": "USART2_TX_PARTIAL",
                           "raw": bytes(x["byte"] for x in bytes_ev[i:min(n, i+24)])})
            i += 4
            continue
        # DSP->MCU 7F 7F 7F
        if b == 0x7F and i + 2 < n and bytes_ev[i+1]["byte"] == 0x7F and bytes_ev[i+2]["byte"] == 0x7F:
            if i + 2 + 17 <= n:
                payload = bytes(x["byte"] for x in bytes_ev[i+3:i+3+17])
                frames.append({
                    "time": bytes_ev[i]["time"], "sample": bytes_ev[i]["sample"],
                    "kind": "USART2_RX", "raw": bytes([0x7F, 0x7F, 0x7F]) + payload,
                    "payload": payload, "marker": payload[16] if len(payload) > 16 else None,
                    "status": payload[15] if len(payload) > 15 else None,
                    "marker_ok": (len(payload) > 16 and payload[16] == 0x5A),
                })
                i += 20
                continue
            frames.append({"time": bytes_ev[i]["time"], "kind": "USART2_RX_PARTIAL",
                           "raw": bytes(x["byte"] for x in bytes_ev[i:min(n, i+20)])})
            i += 3
            continue
        # USART1 panel 55 55 55 DD
        if b == 0x55 and i + 3 < n and bytes_ev[i+1]["byte"] == 0x55 and \
           bytes_ev[i+2]["byte"] == 0x55 and bytes_ev[i+3]["byte"] == 0xDD:
            # gather until A5 (max 64 bytes)
            j = i + 4
            while j < n and bytes_ev[j]["byte"] != 0xA5 and j - i < 64:
                j += 1
            if j < n and bytes_ev[j]["byte"] == 0xA5:
                raw = bytes(x["byte"] for x in bytes_ev[i:j+1])
                frames.append(parse_usart1_frame(raw, bytes_ev[i]["time"], bytes_ev[i]["sample"]))
                i = j + 1
                continue
        i += 1
    return frames

def parse_usart1_frame(raw, t, smp):
    """raw starts with 55 55 55 DD and ends A5."""
    body = raw[4:-1]           # without sync and A5
    f = {"time": t, "sample": smp, "kind": "USART1", "raw": raw, "body": body}
    if len(body) >= 6 and body[0] in (0xA1, 0xA2):
        # request: cmd sub p1 p2 p3 xor
        f["dir"] = "REQ"
        f["cmd"] = body[0]; f["sub"] = body[1]
        f["p1"], f["p2"], f["p3"] = body[2], body[3], body[4]
        f["xor_ok"] = (xor_bytes(body[0:5]) == body[5])
    elif len(body) >= 4 and body[0] in (0x51, 0x53, 0x52):
        # response: len type ... xor
        f["dir"] = "RSP"
        f["len"] = body[0]; f["type"] = body[1]
        f["payload"] = body[2:-1]
        f["xor"] = body[-1] if body else None
        f["xor_ok"] = (xor_bytes(body[:-1]) == body[-1]) if len(body) > 1 else None
    else:
        f["dir"] = "?"
    return f

def fmt_hex(bs):
    return " ".join("%02X" % b for b in bs)

def describe(f):
    k = f["kind"]
    if k == "USART2_TX":
        grp = f["group"]
        if grp == 4:
            src = "Bank04[block=%d][rec=%d] data=%s" % (f["p2"], f["p3"], fmt_hex(f["data"]))
        elif grp == 9:
            src = "global rec=%d (0=G0,1=G1,2=G2) data=%s" % (f["p3"], fmt_hex(f["data"]))
        else:
            src = "grp=%d p2=%d p3=%d data=%s" % (grp, f["p2"], f["p3"], fmt_hex(f["data"]))
        return "TX grp=0x%02X %s flag=0x%02X xor=%02X %s" % (
            grp, src, f["flag"], f["xor"], "OK" if f["xor_ok"] else "FAIL(calc=%02X)" % f["calc_xor"])
    if k == "USART2_RX":
        return "RX payload=%s status=0x%02X marker=0x%02X %s" % (
            fmt_hex(f["payload"]), f["status"], f["marker"],
            "OK" if f["marker_ok"] else "MARKER_BAD")
    if k == "USART1":
        if f.get("dir") == "REQ":
            return "USART1 REQ cmd=%02X sub=%02X p1=%02X p2=%02X p3=%02X xor %s" % (
                f["cmd"], f["sub"], f["p1"], f["p2"], f["p3"], "OK" if f["xor_ok"] else "FAIL")
        if f.get("dir") == "RSP":
            return "USART1 RSP type=%02X len=%d payload=%s xor %s" % (
                f["type"], f["len"], fmt_hex(f["payload"]), "OK" if f["xor_ok"] else "FAIL")
        return "USART1 raw=%s" % fmt_hex(f["raw"])
    return "%s raw=%s" % (k, fmt_hex(f["raw"]))

# ----------------------------------------------------------------------------
# bitstream synthesis for self-test
# ----------------------------------------------------------------------------
def make_uart_bistream(data_bytes, baud, rate, invert=False, lsb_first=True):
    spb = rate / float(baud)
    out = bytearray()
    idle = 1 if not invert else 0
    # idle 2 bits
    out += bytes([idle]) * int(spb * 2)
    for b in data_bytes:
        bits = [(b >> i) & 1 for i in range(8)] if lsb_first else [(b >> (7 - i)) & 1 for i in range(8)]
        seq = [0] + bits + [1]  # start, data, stop
        for s in seq:
            v = (s ^ 1) if invert else s
            out += bytes([v]) * max(1, int(round(spb)))
    out += bytes([idle]) * int(spb * 2)
    return bytearray(out)

def gen_uart_stream(data_bytes, baud, rate, invert=False, lsb_first=True):
    """Generate exact-timing UART bitstream (fractional spb handled with running position)."""
    spb = rate / float(baud)
    out = bytearray()
    idle = 1 if not invert else 0
    pos = 0.0
    def emit(level, dur):
        nonlocal pos
        end = pos + dur
        while len(out) < int(end):
            out.append(level)
        pos = end
    emit(idle, spb * 2)
    for b in data_bytes:
        bits = [(b >> i) & 1 for i in range(8)] if lsb_first else [(b >> (7 - i)) & 1 for i in range(8)]
        for s in [0] + bits + [1]:
            v = (s ^ 1) if invert else s
            emit(v, spb)
    emit(idle, spb * 2)
    return out

def self_test():
    import tempfile
    ok = True
    rate = 1000000
    baud = 57600
    # Build samples exactly with fractional timing by resampling: use 1.2 MHz? Keep integer-ish:
    # Use rate=1152000 -> spb=20 samples exactly.
    rate = 1152000
    # 1) USART2 TX frame group 4 block 2 rec 0x1f data 8 bytes
    frame = bytes([0x5A, 0x5A, 0x5A, 0xEE, 0x51, 0x01, 0x03, 0x04, 0x02, 0x1F, 0x00, 0x08,
                   0x58, 0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0x06,
                   0x02, 0x1F])
    x = xor_bytes(bytes([0x51, 0x01, 0x03]) + frame[7:22])
    frame = frame + bytes([x, 0xAA])
    # 2) USART2 RX frame 7F7F7F + 17 bytes ending 5A
    payload = bytes(range(0x10, 0x10 + 15)) + bytes([0x30, 0x5A])
    rx = bytes([0x7F, 0x7F, 0x7F]) + payload
    # 3) USART1 request
    req = bytes([0x55, 0x55, 0x55, 0xDD, 0xA1, 0x04, 0x00, 0x0C, 0x00])
    req = req + bytes([xor_bytes(req[4:9]), 0xA5])
    # directions concatenated with fake inter-frame gap
    stream = bytearray([1]) * int(rate / baud * 5)
    for b in frame:
        stream += make_uart_bistream([b], baud, rate)[int(rate / baud) * 2:int(rate / baud) * 2 + int(rate / baud) * 10]
    stream += bytearray([1]) * int(rate / baud * 2)
    for b in rx:
        stream += make_uart_bistream([b], baud, rate)[int(rate / baud) * 2:int(rate / baud) * 2 + int(rate / baud) * 10]
    stream += bytearray([1]) * int(rate / baud * 2)
    for b in req:
        stream += make_uart_bistream([b], baud, rate)[int(rate / baud) * 2:int(rate / baud) * 2 + int(rate / baud) * 10]
    stream += bytearray([1]) * int(rate / baud * 2)
    sig = Signal(stream, rate)
    ev = decode_uart(sig, baud)
    got = bytes(e["byte"] for e in ev)
    expect = frame + rx + req
    print("self-test: decoded %d bytes, expected %d" % (len(got), len(expect)))
    if got != expect:
        print("  MISMATCH")
        print("  got:", fmt_hex(got[:80]))
        print("  exp:", fmt_hex(expect[:80]))
        ok = False
    frames = parse_frames_usart2([{"byte": e["byte"], "time": e["time"], "sample": e["sample"]} for e in ev])
    for f in frames:
        print("  ", describe(f))
    kinds = [f["kind"] for f in frames]
    if "USART2_TX" not in kinds or "USART2_RX" not in kinds or "USART1" not in kinds:
        print("  frame parse missing kinds:", kinds)
        ok = False
    # checks
    f0 = [f for f in frames if f["kind"] == "USART2_TX"][0]
    if not f0["xor_ok"] or f0["data"] != bytes([0x58, 0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0x06]):
        print("  TX frame fields wrong", f0)
        ok = False
    frx = [f for f in frames if f["kind"] == "USART2_RX"][0]
    if not frx["marker_ok"] or frx["payload"] != payload:
        print("  RX frame fields wrong", frx)
        ok = False
    freq = [f for f in frames if f["kind"] == "USART1"][0]
    if not freq.get("xor_ok"):
        print("  USART1 frame xor wrong", freq)
        ok = False
    # 4) inverted & msb-first roundtrip
    stream2 = make_uart_bistream([0xA5, 0x5A, 0x00, 0xFF], baud, rate, invert=True, lsb_first=False)
    sig2 = Signal(stream2, rate)
    ev2 = decode_uart(sig2, baud, invert=True, lsb_first=False)
    if bytes(e["byte"] for e in ev2) != bytes([0xA5, 0x5A, 0x00, 0xFF]):
        print("  invert/lsb-first variant failed", [hex(e['byte']) for e in ev2])
        ok = False
    # 5) .sr roundtrip via temp zip
    with tempfile.TemporaryDirectory() as d:
        p = os.path.join(d, "t.sr")
        with zipfile.ZipFile(p, "w") as z:
            z.writestr("metadata", "[global]\nsigrok version=0.6.0\n\n[device 1]\ncapturefile=logic-1\ntotal probes=2\nsamplerate=1152000\nunitsize=1\nprobe1=TX\nprobe2=RX\n")
            # channel 0 = tx stream, channel 1 = constant 1
            z.writestr("logic-1-1", bytes(((b & 1) | 0x02) for b in stream))
        s = load_sr(p, channel=0)
        evs = decode_uart(s, baud)
        if bytes(e["byte"] for e in evs) != expect:
            print("  .sr load/decode failed")
            ok = False
    # 6) non-integer samples-per-bit (1 MHz capture, 57600 baud -> 17.36 spb) + 115200 baud
    for rate2, baud2 in ((1000000, 57600), (1000000, 115200), (2000000, 115200), (2000000, 57600)):
        data2 = bytes([0x5A, 0x5A, 0x5A, 0xEE, 0x51, 0x01, 0x03, 0x09, 0x00, 0x01, 0x00,
                       0x08, 0x42, 0x00, 0x19, 0x00, 0x00, 0x32, 0x01, 0x00, 0x00, 0x01])
        data2 += bytes([xor_bytes(data2[4:22]), 0xAA])
        st = gen_uart_stream(data2, baud2, rate2)
        ev3 = decode_uart(Signal(st, rate2), baud2)
        fr3 = parse_frames_usart2([{"byte": e["byte"], "time": e["time"], "sample": e["sample"]} for e in ev3])
        if not fr3 or not fr3[0].get("xor_ok"):
            print("  baud/rate variant failed rate=%d baud=%d: %s" % (rate2, baud2, bytes(e['byte'] for e in ev3).hex()))
            ok = False
    # 7) corrupted checksum must be flagged
    bad = bytearray(frame); bad[22] ^= 0x55
    st = gen_uart_stream(bytes(bad), baud, 1152000)
    ev4 = decode_uart(Signal(st, 1152000), baud)
    fr4 = parse_frames_usart2([{"byte": e["byte"], "time": e["time"], "sample": e["sample"]} for e in ev4])
    if not fr4 or fr4[0].get("kind") != "USART2_TX" or fr4[0].get("xor_ok") is not False:
        print("  bad-checksum detection failed")
        ok = False
    # 8) raw loader roundtrip
    with tempfile.TemporaryDirectory() as d:
        p = os.path.join(d, "x.raw")
        open(p, "wb").write(bytes(((b & 1) | 0x02) for b in stream))
        s = load_raw(p, 1152000, 0)
        evs = decode_uart(s, baud)
        if bytes(e["byte"] for e in evs) != expect:
            print("  raw load/decode failed")
            ok = False
    print("SELF-TEST", "PASS" if ok else "FAIL")
    return 0 if ok else 1

# ----------------------------------------------------------------------------
# main
# ----------------------------------------------------------------------------
def main():
    ap = argparse.ArgumentParser(description="ZAC-009 USART2/USART1 offline decoder")
    ap.add_argument("--self-test", action="store_true")
    ap.add_argument("--sr", help="sigrok .sr capture")
    ap.add_argument("--raw", help="raw sample file")
    ap.add_argument("--csv", help="text capture (sample,value or 0/1 lines)")
    ap.add_argument("--rate", type=int, default=None, help="samplerate Hz (required for --raw/--csv)")
    ap.add_argument("--channel", type=int, default=0, help="channel/bit index (default 0; repeatable via --chan spec)")
    ap.add_argument("--chans", help="e.g. 0:TX,1:RX  (decode each channel separately)")
    ap.add_argument("--unitsize", type=int, default=1)
    ap.add_argument("--baud", type=int, default=57600)
    ap.add_argument("--invert", action="store_true")
    ap.add_argument("--msb-first", action="store_true")
    ap.add_argument("--parity", choices=["none", "even", "odd"], default="none")
    ap.add_argument("--stop", type=int, default=1)
    ap.add_argument("--show-bytes", action="store_true", help="also dump decoded bytes")
    ap.add_argument("--max-frames", type=int, default=0)
    a = ap.parse_args()

    if a.self_test:
        sys.exit(self_test())

    specs = []
    if a.chans:
        for item in a.chans.split(","):
            ch, _, lab = item.partition(":")
            specs.append((int(ch), lab or ("ch%s" % ch)))
    else:
        specs.append((a.channel, "ch%d" % a.channel))

    for ch, label in specs:
        if a.sr:
            sig = load_sr(a.sr, ch)
        elif a.raw:
            if not a.rate:
                raise SystemExit("--rate required with --raw")
            sig = load_raw(a.raw, a.rate, ch, a.unitsize)
        elif a.csv:
            if not a.rate:
                raise SystemExit("--rate required with --csv")
            sig = load_csv(a.csv, a.rate, ch)
        else:
            raise SystemExit("need --sr/--raw/--csv or --self-test")
        ev = decode_uart(sig, a.baud, invert=a.invert, lsb_first=not a.msb_first,
                         parity=a.parity, stop_bits=a.stop)
        print("# dir=%s  samples=%d rate=%d baud=%d bytes=%d" % (
            label, len(sig), sig.rate, a.baud, len(ev)))
        if a.show_bytes:
            for e in ev:
                print("  byte t=%.6f s=%d 0x%02X%s" % (
                    e["time"], e["sample"], e["byte"], "" if e["stop_ok"] else " FRAMING_ERR"))
        frames = parse_frames_usart2(ev)
        if a.max_frames:
            frames = frames[:a.max_frames]
        for f in frames:
            print("t=%.6f (%s) %s" % (f["time"], label, describe(f)))
        if not frames:
            print("  no framed messages; raw bytes:", fmt_hex([e["byte"] for e in ev[:64]]))

if __name__ == "__main__":
    main()
