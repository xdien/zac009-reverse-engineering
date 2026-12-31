#!/usr/bin/env python3
"""Offline cold-boot sequence decoder for ZAC-009 USART2 captures.

Reads a sigrok ``.sr`` capture (ch0 = MCU->DSP TX, ch1 = DSP->MCU RX, 57600
8N1), parses the frames with :mod:`u2dec`, classifies the boot phases from
their structure, lists the group-9 global frames and reconstructs Bank04
from the group-4 bulk sweep (blocks 0..9 x records 0..35, 8 bytes each).

Strictly offline and read-only: the capture is opened for reading only, and
nothing talks to a serial port, HID device, network or the device itself.

The phase vocabulary comes from the static firmware analysis
(``mcu-to-dsp-track-c-dsp-response-mode.md`` and ``startup-clock-dsp.md``):

* ``FUN_08008cc4``  -- handshake loop: resend group 4 block 0 record 31
  (flag 0) until the peer-ready flag ``0x200001C0`` is set;
* ``FUN_0800a0c0``  -- mode apply: close G1[6] gate, send (9,0,1) then
  (9,0,0), restore G1[6] and send (9,0,1);
* ``FUN_080089e0``  -- startup bulk: set ``0x200001C1`` (frame flag byte) to
  1, close gate, send (9,0,1) then (9,0,0), sweep 10 x 36 group-4 records,
  restore gate + send (9,0,1), clear the flag.

The frame ``flag`` byte is the serializer flag ``RAM[0x200001C1]``.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import statistics
import sys
from typing import Dict, Iterable, List, Optional, Sequence, Tuple

_HERE = os.path.dirname(os.path.abspath(__file__))
if _HERE not in sys.path:
    sys.path.insert(0, _HERE)

import u2dec  # noqa: E402

BLOCKS = 10
RECORDS = 36
GAP_SPLIT_S = 0.06     # break a run when the inter-frame gap exceeds this
STEADY_MIN = 50        # run length that counts as the steady resend loop

MODE_APPLY_TAGS = ("g9_r1_gated_f0", "g9_r0_f0", "g9_r1_f0")
BULK_PROLOGUE_TAGS = ("g9_r1_gated_f1", "g9_r0_f1")


# ---------------------------------------------------------------------------
# decoding
# ---------------------------------------------------------------------------
def sha256_file(path: str) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as fh:
        for chunk in iter(lambda: fh.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def _decode_channel(path: str, channel: int, baud: int):
    sig = u2dec.load_sr(path, channel)
    events = u2dec.decode_uart(sig, baud)
    frames = u2dec.parse_frames_usart2(events)
    return sig, events, frames


def tx_tag(frame: dict) -> str:
    """Structural tag for one MCU->DSP frame (group + record + flag + gate)."""
    if frame["group"] == 4:
        return "bank04_retry" if frame["flag"] == 0 else "bank04_bulk"
    if frame["group"] == 9:
        rec = frame["p3"]
        if rec == 1 and frame["data"][6] == 0:
            return "g9_r1_gated_f%d" % frame["flag"]
        return "g9_r%d_f%d" % (rec, frame["flag"])
    return "g%d_f%d" % (frame["group"], frame["flag"])


def decode_tx_frames(sr_path: str, baud: int = 57600) -> List[dict]:
    """MCU->DSP (ch0) frames only -- convenience for tests and analysis."""
    _sig, _ev, frames = _decode_channel(sr_path, 0, baud)
    return [f for f in frames if f["kind"] == "USART2_TX"]


# ---------------------------------------------------------------------------
# segmentation / phase classification
# ---------------------------------------------------------------------------
def segment_frames(tx_frames: Sequence[dict], gap_split_s: float = GAP_SPLIT_S) -> List[dict]:
    """Split TX frames into runs of equal tag, also breaking on long gaps."""
    segs: List[dict] = []
    for idx, f in enumerate(tx_frames):
        tag = tx_tag(f)
        if (segs and segs[-1]["tag"] == tag
                and f["time"] - segs[-1]["t1"] <= gap_split_s):
            seg = segs[-1]
            seg["last_index"] = idx
            seg["count"] += 1
            seg["t1"] = f["time"]
        else:
            segs.append({"tag": tag, "first_index": idx, "last_index": idx,
                         "count": 1, "t0": f["time"], "t1": f["time"]})
    for seg in segs:
        times = [tx_frames[i]["time"]
                 for i in range(seg["first_index"], seg["last_index"] + 1)]
        deltas = [times[i + 1] - times[i] for i in range(len(times) - 1)]
        seg["period_ms_median"] = round(statistics.median(deltas) * 1e3, 3) if deltas else None
    return segs


def classify_phases(tx_frames: Sequence[dict], segs: Sequence[dict]) -> List[dict]:
    """Label the segments with the boot-phase vocabulary."""
    phases: List[dict] = []

    def add(name: str, group: Sequence[dict], **extra) -> None:
        phase = {
            "name": name,
            "first_index": group[0]["first_index"],
            "last_index": group[-1]["last_index"],
            "count": sum(s["count"] for s in group),
            "t0": group[0]["t0"],
            "t1": group[-1]["t1"],
            "tags": [s["tag"] for s in group],
        }
        times = [tx_frames[i]["time"]
                 for i in range(phase["first_index"], phase["last_index"] + 1)]
        deltas = [times[i + 1] - times[i] for i in range(len(times) - 1)]
        phase["period_ms_median"] = round(statistics.median(deltas) * 1e3, 3) if deltas else None
        phase.update(extra)
        phases.append(phase)

    i = 0
    while i < len(segs):
        seg = segs[i]
        tags = tuple(s["tag"] for s in segs[i:i + 3])
        if tags == MODE_APPLY_TAGS:
            mode = tx_frames[segs[i + 1]["first_index"]]["data"][0]
            add("mode_apply", segs[i:i + 3], mode=mode)
            i += 3
            continue
        if tuple(s["tag"] for s in segs[i:i + 2]) == BULK_PROLOGUE_TAGS:
            add("bulk_prologue", segs[i:i + 2])
            i += 2
            continue
        if seg["tag"] == "bank04_retry":
            add("handshake_retry", [seg])
        elif seg["tag"] == "bank04_bulk":
            add("bulk_sweep", [seg])
        elif seg["tag"] == "g9_r1_f1":
            add("bulk_epilogue", [seg])
        elif seg["count"] >= STEADY_MIN:
            add("steady_resend", [seg])
        else:
            add("unclassified", [seg])
        i += 1
    return phases


# ---------------------------------------------------------------------------
# Bank04 reconstruction
# ---------------------------------------------------------------------------
def bank04_records(tx_frames: Sequence[dict]) -> Dict[Tuple[int, int], bytes]:
    """{(block, record): 8 payload bytes} from the flag=1 group-4 sweep."""
    out: Dict[Tuple[int, int], bytes] = {}
    for f in tx_frames:
        if f["group"] == 4 and f["flag"] == 1:
            key = (f["p2"], f["p3"])
            if key in out:
                raise ValueError("duplicate Bank04 record %r in sweep" % (key,))
            out[key] = bytes(f["data"])
    return out


def bank04_bytes(tx_frames: Sequence[dict]) -> bytes:
    """Reconstructed Bank04 in block-then-record order (10 x 36 x 8 bytes)."""
    recs = bank04_records(tx_frames)
    missing = [(b, r) for b in range(BLOCKS) for r in range(RECORDS) if (b, r) not in recs]
    if missing:
        raise ValueError("incomplete Bank04 sweep, missing %d records: %r"
                         % (len(missing), missing[:8]))
    return b"".join(recs[(b, r)] for b in range(BLOCKS) for r in range(RECORDS))


# ---------------------------------------------------------------------------
# full summary
# ---------------------------------------------------------------------------
def decode_capture(sr_path: str, baud: int = 57600) -> dict:
    """Decode a capture and return the full structural summary."""
    tx_sig, _tx_ev, tx_all = _decode_channel(sr_path, 0, baud)
    _rx_sig, _rx_ev, rx_all = _decode_channel(sr_path, 1, baud)

    tx_frames = [f for f in tx_all if f["kind"] == "USART2_TX"]
    tx_partial = [f for f in tx_all if f["kind"] != "USART2_TX"]
    rx_frames = [f for f in rx_all if f["kind"] == "USART2_RX"]
    rx_partial = [f for f in rx_all if f["kind"] != "USART2_RX"]

    segs = segment_frames(tx_frames)
    phases = classify_phases(tx_frames, segs)

    # gaps big enough to break a run (also reported for the timeline)
    gaps = []
    for i in range(len(tx_frames) - 1):
        dt = tx_frames[i + 1]["time"] - tx_frames[i]["time"]
        if dt > GAP_SPLIT_S:
            gaps.append({"after_index": i, "from": round(tx_frames[i]["time"], 4),
                         "to": round(tx_frames[i + 1]["time"], 4),
                         "gap_ms": round(dt * 1e3, 1)})

    # group-9 global frames: full list for the non-steady ones + summary
    steady_idx = set()
    for p in phases:
        if p["name"] == "steady_resend":
            steady_idx.update(range(p["first_index"], p["last_index"] + 1))
    globals_all = [(i, f) for i, f in enumerate(tx_frames) if f["group"] == 9]
    globals_summary: Dict[str, dict] = {}
    for i, f in globals_all:
        key = "r%d flag=%d data=%s" % (f["p3"], f["flag"], f["data"].hex())
        ent = globals_summary.setdefault(key, {"rec": f["p3"], "flag": f["flag"],
                                               "data": f["data"].hex(),
                                               "count": 0, "first_t": f["time"],
                                               "last_t": f["time"]})
        ent["count"] += 1
        ent["last_t"] = f["time"]
    globals_frames = [{"index": i, "time": round(f["time"], 4), "rec": f["p3"],
                       "flag": f["flag"], "data": f["data"].hex(),
                       "gate_byte": f["data"][6] if f["p3"] == 1 else None}
                      for i, f in globals_all if i not in steady_idx]

    # DSP->MCU payload eras (zero14 before init vs data14 after)
    eras: List[dict] = []
    for f in rx_frames:
        sig = "zero14" if f["payload"][:14] == bytes(14) else "data14"
        if eras and eras[-1]["signature"] == sig:
            eras[-1]["t1"] = round(f["time"], 4)
            eras[-1]["count"] += 1
        else:
            eras.append({"signature": sig, "t0": round(f["time"], 4),
                         "t1": round(f["time"], 4), "count": 1})

    recs = bank04_records(tx_frames)
    try:
        raw = bank04_bytes(tx_frames)
        bank04_sha = hashlib.sha256(raw).hexdigest()
        complete = True
    except ValueError:
        raw = b""
        bank04_sha = None
        complete = False

    return {
        "source": {
            "path": sr_path,
            "sha256": sha256_file(sr_path),
            "samplerate_hz": tx_sig.rate,
            "samples": len(tx_sig),
            "duration_s": len(tx_sig) / float(tx_sig.rate),
        },
        "tx": {
            "frames": len(tx_frames),
            "xor_ok": sum(1 for f in tx_frames if f["xor_ok"]),
            "partials": len(tx_partial),
            "first_t": tx_frames[0]["time"] if tx_frames else None,
            "last_t": tx_frames[-1]["time"] if tx_frames else None,
        },
        "rx": {
            "frames": len(rx_frames),
            "marker_ok": sum(1 for f in rx_frames if f["marker_ok"]),
            "partials": len(rx_partial),
            "first_t": rx_frames[0]["time"] if rx_frames else None,
            "last_t": rx_frames[-1]["time"] if rx_frames else None,
            "eras": eras,
            "status_values": sorted({"0x%02x" % f["status"] for f in rx_frames}),
        },
        "phases": phases,
        "gaps": gaps,
        "globals_frames": globals_frames,
        "globals_summary": list(globals_summary.values()),
        "bank04": {
            "complete": complete,
            "blocks": BLOCKS,
            "records_per_block": RECORDS,
            "records": len(recs),
            "bytes": len(raw),
            "sha256": bank04_sha,
            "records_list": [
                {"block": b, "rec": r, "data": recs[(b, r)].hex()}
                for (b, r) in sorted(recs)
            ],
        },
    }


# ---------------------------------------------------------------------------
# CLI
# ---------------------------------------------------------------------------
def _print_report(summary: dict) -> None:
    s = summary["source"]
    print("# capture %s" % s["path"])
    print("# sha256 %s  %.2f s  %d Hz  %d samples"
          % (s["sha256"], s["duration_s"], s["samplerate_hz"], s["samples"]))
    print("# TX frames=%d xor_ok=%d partials=%d"
          % (summary["tx"]["frames"], summary["tx"]["xor_ok"], summary["tx"]["partials"]))
    print("# RX frames=%d marker_ok=%d partials=%d"
          % (summary["rx"]["frames"], summary["rx"]["marker_ok"],
             summary["rx"]["partials"]))
    print("# phases:")
    for p in summary["phases"]:
        extra = (" mode=0x%02X" % p["mode"]) if "mode" in p else ""
        print("  %-16s n=%-4d %8.4f -> %8.4f s  period=%s ms%s"
              % (p["name"], p["count"], p["t0"], p["t1"],
                 p.get("period_ms_median"), extra))
    print("# gaps > %d ms:" % int(GAP_SPLIT_S * 1000))
    for g in summary["gaps"]:
        print("  %.1f ms  %.4f -> %.4f (after frame %d)"
              % (g["gap_ms"], g["from"], g["to"], g["after_index"]))
    print("# group-9 frames outside the steady loop:")
    for g in summary["globals_frames"]:
        print("  #%d t=%.4f rec=%d flag=%d data=%s"
              % (g["index"], g["time"], g["rec"], g["flag"], g["data"]))
    b = summary["bank04"]
    print("# bank04 complete=%s records=%d bytes=%d sha256=%s"
          % (b["complete"], b["records"], b["bytes"], b["sha256"]))
    for era in summary["rx"]["eras"]:
        print("# rx era %s n=%d %.4f -> %.4f"
              % (era["signature"], era["count"], era["t0"], era["t1"]))


def main(argv: Optional[Sequence[str]] = None) -> int:
    ap = argparse.ArgumentParser(description="ZAC-009 USART2 cold-boot offline decoder")
    ap.add_argument("--sr", required=True, help="sigrok .sr capture (ch0=TX, ch1=RX)")
    ap.add_argument("--baud", type=int, default=57600)
    ap.add_argument("--json", help="write the full summary as JSON here")
    ap.add_argument("--bank04", help="write reconstructed Bank04 binary here")
    ap.add_argument("--quiet", action="store_true", help="do not print the text report")
    a = ap.parse_args(argv)

    summary = decode_capture(a.sr, a.baud)
    if not a.quiet:
        _print_report(summary)
    if a.json:
        with open(a.json, "w", encoding="utf-8") as fh:
            json.dump(summary, fh, indent=1)
        print("# wrote %s" % a.json)
    if a.bank04:
        raw = bank04_bytes([
            {"group": 4, "p2": r["block"], "p3": r["rec"],
             "data": bytes.fromhex(r["data"]), "flag": 1}
            for r in summary["bank04"]["records_list"]])
        with open(a.bank04, "wb") as fh:
            fh.write(raw)
        print("# wrote %s (%d bytes)" % (a.bank04, len(raw)))
    return 0


if __name__ == "__main__":
    sys.exit(main())
