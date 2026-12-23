#!/usr/bin/env python3
"""
test-all-modes.py — ZAC-009 (MLPH-EV1.03) mode sweep + preset export + comparison
===================================================================================

MỤC ĐÍCH
    Với từng mode trong G0[0] (0x00..0x05):
      1. Đọc G0 hiện tại (A2 09 02)
      2. Chỉ thay byte 0 = mode
      3. Ghi G0 (A1 09 02, payload 8 byte)
      4. Đọc lại G0 để xác nhận byte 0
      5. Export Bank 04 (và Bank 03) ra export-mode-XX/ bằng thư viện python-zac009
      6. Chờ user nghe/đo outputs H1..H10 rồi ghi chú
      7. Ghi nhận trạng thái liên quan (G0/G1/G2 + ghi chú BT)
    Cuối cùng: restore mode ban đầu, tạo modes-comparison.md

CÁCH DÙNG (trên máy Gentoo có amp nối USB, KHÔNG chạy đồng thời app hãng)
    # 1) Xem trước frame, không mở thiết bị:
    python3 test-all-modes.py --dry-run

    # 2) Chạy đủ 6 mode:
    python3 test-all-modes.py

    # 3) Chỉ test các mode còn thiếu (không đụng 02/04 đã test):
    python3 test-all-modes.py --modes 00,01,03,05

    # 4) Chỉ định serial nếu có >1 thiết bị khớp VID/PID:
    python3 test-all-modes.py --serial 497521743638 --address 01

    # 5) Không hỏi xác nhận đầu (vẫn chờ Enter sau mỗi mode nếu là TTY):
    python3 test-all-modes.py --yes

    # 6) Chạy không tương tác (không chờ test outputs):
    python3 test-all-modes.py --no-wait

GHI CHÚ AN TOÀN
    - Lệnh ghi duy nhất là A1 09 02 (ghi G0 = 8 byte, EEPROM 0x390). Không factory reset.
    - Chỉ thay byte 0; các byte 1..7 lấy nguyên từ G0 đọc lại ngay trước khi ghi.
    - Ghi mode sẽ làm firmware mute tạm ~50ms (G1+6 gate) và có thể đổi PB9. Bình thường.
    - Nếu PB8 đang ở mức cao, firmware ép mode RAM = 2 -> đọc lại sẽ ra 02 dù đã ghi
      mode khác. Script sẽ cảnh báo, vẫn export đúng trạng thái thực tế.
    - Không kiểm /*chứng minh*/ được Bluetooth qua USB: firmware MLPH-EV1.03 không có
      stack/chuỗi BT và không có opcode đọc trạng thái BT. Ba giá trị G0/G1/G2 được ghi
      lại làm bằng chứng phụ; ghi chú lý do vào log. Xem preset-analysis.md.
    - Script luôn cố restore byte 0 của G0 về mode đọc được lúc bắt đầu (kể cả khi Ctrl+C).
    - Nếu export-mode-XX đã tồn tại, script dừng trước khi gửi bất kỳ lệnh nào.

OUTPUT
    export-mode-XX/            : export của python-zac009 (bank-03.bin, bank-04.bin,
                                 all-banks.bin, manifest.json)
    test-all-modes-log.json    : log từng lệnh/mode + ghi chú người dùng
    modes-comparison.md        : bảng so sánh r33/r35/r31/r32 giữa các mode đã export
"""

from __future__ import annotations

import argparse
import json
import sys
import time
from datetime import datetime, timezone
from pathlib import Path

HERE = Path(__file__).resolve().parent
LIB_DIR = HERE / "python-zac009"
if str(LIB_DIR) not in sys.path:
    sys.path.insert(0, str(LIB_DIR))

from zac009.client import ReadOnlyClient  # noqa: E402
from zac009.export import export_banks  # noqa: E402
from zac009.frame import (  # noqa: E402
    OVERHEAD,
    REPORT_SIZE,
    SYNC,
    Frame,
    ProtocolError,
    Reassembler,
    encode_frame,
    encode_reports,
)
from zac009.hidraw import Hidraw  # noqa: E402

ALL_MODES = (0x00, 0x01, 0x02, 0x03, 0x04, 0x05)
GROUP_GLOBAL = 0x09
OP_G0 = 0x02
OP_G1 = 0x05
OP_G2 = 0x06
SELECTOR_GLOBAL = 0x00
BLOCK_SIZE = 0x128  # 296 = 37 record x 8 byte

R33_OFF = 0x108
R31_OFF = 0xF8
R32_OFF = 0x100
R34_OFF = 0x110
R35_OFF = 0x118
R36_OFF = 0x120

# Gợi ý trạng thái cho người test (in ra trước khi chờ Enter).
H_LABELS = tuple(f"H{i}" for i in range(1, 11))


# ---------------------------------------------------------------------------
# Output / log helpers
# ---------------------------------------------------------------------------

def now_utc() -> str:
    return datetime.now(timezone.utc).isoformat()


def log(msg: str = "") -> None:
    print(msg, flush=True)


# ---------------------------------------------------------------------------
# Raw protocol helper for the two global opcodes python-zac009 does not expose
# (A2/A1 09 02 = G0, A2 09 05/06 = G1/G2). Read-only library stays read-only.
# ---------------------------------------------------------------------------

class GlobalControl:
    """Small, strict frame helper for A2/A1 group 09 global records.

    Every request is a single 64-byte HID report (these payloads are <= 8 bytes).
    Responses are validated: sync, type, echoed key bytes 5..11, length, XOR,
    terminator and zero padding (Reassembler).
    """

    def __init__(self, transport, *, address: int = 1, timeout: float = 1.0):
        if not isinstance(address, int) or not 0 <= address <= 255:
            raise ValueError("address must be one byte")
        if not 0.05 <= timeout <= 10:
            raise ValueError("timeout must be 0.05..10 seconds")
        self._transport = transport
        self._address = address
        self._timeout = timeout

    # -- low level ---------------------------------------------------------

    def _request(self, frame: Frame, expected_payload: int, ok_types: frozenset[int]) -> bytes:
        reports = encode_reports(frame)
        if len(reports) != 1:
            raise ProtocolError("request does not fit one 64-byte report")
        deadline = time.monotonic() + self._timeout
        self._transport.write_report(reports[0], deadline)

        assembler = Reassembler(expected_payload, expected_payload=expected_payload)
        count = (expected_payload + OVERHEAD + REPORT_SIZE - 1) // REPORT_SIZE
        result = None
        for index in range(count):
            report = self._transport.read_report(deadline)
            if index == 0:
                if len(report) != REPORT_SIZE or report[:4] != SYNC:
                    raise ProtocolError("response: bad sync")
                if report[4] not in ok_types:
                    raise ProtocolError(f"response: unexpected type 0x{report[4]:02X}")
                if report[5:12] != frame.response_key:
                    raise ProtocolError(
                        "response: echo mismatch "
                        f"(got {report[5:12].hex()} want {frame.response_key.hex()})"
                    )
            result = assembler.feed(report)
            if result is not None:
                break
        response = assembler.finish()
        if response.kind not in ok_types:
            raise ProtocolError(f"response: type 0x{response.kind:02X}")
        if len(response.payload) != expected_payload:
            raise ProtocolError(
                f"response: payload length {len(response.payload)} != {expected_payload}"
            )
        return response.payload

    # -- public operations -------------------------------------------------

    def read_g0(self) -> bytes:
        """A2 09 02 selector 00 -> 8-byte G0 (G0[0] = mode)."""
        frame = Frame(0xA2, self._address, 0, GROUP_GLOBAL, OP_G0, SELECTOR_GLOBAL)
        return self._request(frame, 8, frozenset({0x53}))

    def write_g0(self, payload: bytes) -> None:
        """A1 09 02 selector 00, 8-byte payload. Firmware replies 0x51 len 0."""
        if not isinstance(payload, (bytes, bytearray)) or len(payload) != 8:
            raise ValueError("G0 payload must be exactly 8 bytes")
        frame = Frame(
            0xA1, self._address, 0, GROUP_GLOBAL, OP_G0, SELECTOR_GLOBAL, b"\x00\x00", bytes(payload)
        )
        self._request(frame, 0, frozenset({0x51}))

    def read_g1(self) -> bytes:
        frame = Frame(0xA2, self._address, 0, GROUP_GLOBAL, OP_G1, SELECTOR_GLOBAL)
        return self._request(frame, 8, frozenset({0x53}))

    def read_g2(self) -> bytes:
        frame = Frame(0xA2, self._address, 0, GROUP_GLOBAL, OP_G2, SELECTOR_GLOBAL)
        return self._request(frame, 8, frozenset({0x53}))


def g0_write_frame(address: int, payload: bytes) -> Frame:
    return Frame(0xA1, address, 0, GROUP_GLOBAL, OP_G0, SELECTOR_GLOBAL, b"\x00\x00", bytes(payload))


def g0_read_frame(address: int) -> Frame:
    return Frame(0xA2, address, 0, GROUP_GLOBAL, OP_G0, SELECTOR_GLOBAL)


# ---------------------------------------------------------------------------
# Bluetooth status: what can and cannot be queried over USB
# ---------------------------------------------------------------------------

def bluetooth_note(g0: bytes, g1: bytes, g2: bytes) -> dict:
    """Static finding: MLPH-EV1.03 has no Bluetooth stack / BT status opcode.

    The only firmware-visible input-select signal is mode -> PB9 GPIO (set only
    for mode 2) and the mode byte forwarded to the peer DSP in USART2 09/r0.
    G0+2 bit1 tracks peer status (status & 0x30 -> bit 0x02) - that is the DSP
    link status, not a proven Bluetooth state.
    """
    return {
        "usb_status_query_available": False,
        "reason": (
            "MLPH-EV1.03 flash_64k.bin contains no Bluetooth stack/strings and no "
            "proven USB opcode for BT state; mode is sent to the peer over USART2 "
            "09/r0 and PB9 is set only for mode 2. BT state must be observed "
            "externally (LED / BT tool on host / schematic)."
        ),
        "g0": g0.hex(" "),
        "g1": g1.hex(" "),
        "g2": g2.hex(" "),
        "mode_byte": g0[0],
        "g0_byte2": g0[2],
        "g0_byte2_peer_status_bit": bool(g0[2] & 0x02),
        "note": "G0+2 bit1 = peer status bit (DSP link), NOT proven Bluetooth state.",
    }


# ---------------------------------------------------------------------------
# Mode sweep
# ---------------------------------------------------------------------------

def parse_modes(text: str) -> list[int]:
    modes: list[int] = []
    for piece in text.split(","):
        piece = piece.strip().lower().removeprefix("0x")
        if not piece:
            continue
        try:
            value = int(piece, 16)
        except ValueError as exc:
            raise ValueError(f"invalid mode value: {piece!r}") from exc
        if value not in ALL_MODES:
            raise ValueError(f"mode 0x{value:02X} outside 0x00..0x05")
        if value not in modes:
            modes.append(value)
    if not modes:
        raise ValueError("no modes selected")
    return modes


def ask_observation(mode: int, no_wait: bool) -> str:
    banner = (
        "\n" + "=" * 72 + "\n"
        f">>> MODE 0x{mode:02X} đã áp dụng và export xong.\n"
        ">>> Hãy test outputs H1..H10 (nghe/đo). Ghi lại: output nào full / sub /\n"
        ">>> im lặng; H9 có phát không; mode có làm mất tiếng toàn bộ không.\n"
        + "=" * 72
    )
    log(banner)
    if no_wait:
        return ""
    if not sys.stdin.isatty():
        log("stdin không phải TTY -> bỏ qua chờ (dùng --no-wait để tắt thông báo này).")
        return ""
    try:
        return input(f"Ghi chú cho mode 0x{mode:02X} (Enter để trống): ").strip()
    except (EOFError, KeyboardInterrupt):
        log("")
        return ""


def run_sweep(args) -> int:
    modes = parse_modes(args.modes)
    outdir = Path(args.outdir).resolve()
    outdir.mkdir(parents=True, exist_ok=True)

    existing = [outdir / f"export-mode-{m:02X}" for m in modes if (outdir / f"export-mode-{m:02X}").exists()]
    if existing:
        log("ERROR: các thư mục export đã tồn tại (export_banks không ghi đè):")
        for path in existing:
            log(f"  {path}")
        log("Hãy đổi tên/di chuyển chúng rồi chạy lại.")
        return 2

    log_file = outdir / "test-all-modes-log.json"
    log_data = {
        "schema": "zac009-mode-sweep-v1",
        "utc_started": now_utc(),
        "modes_requested": [f"0x{m:02X}" for m in modes],
        "address": args.address,
        "events": [],
        "per_mode": [],
        "restore": None,
    }

    def save_log() -> None:
        log_file.write_text(json.dumps(log_data, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")

    with Hidraw(serial=args.serial) as transport:
        control = GlobalControl(transport, address=args.address, timeout=args.timeout)
        reader = ReadOnlyClient(transport, address=args.address, timeout=args.timeout)

        version = reader.read_version()
        log(f"Version: {version.decode('ascii', 'replace')!r}  device={transport.device.node}")

        g0_initial = control.read_g0()
        g1_initial = control.read_g1()
        g2_initial = control.read_g2()
        original_mode = g0_initial[0]
        restore_mode = args.restore if args.restore is not None else original_mode
        log(f"G0 ban đầu: {g0_initial.hex(' ')}  -> mode 0x{original_mode:02X}")
        log(f"G1: {g1_initial.hex(' ')}   G2: {g2_initial.hex(' ')}")
        log(f"Restore mode sau khi xong: 0x{restore_mode:02X}")

        log_data["version"] = version.decode("ascii", "replace")
        log_data["g0_initial"] = g0_initial.hex(" ")
        log_data["g1_initial"] = g1_initial.hex(" ")
        log_data["g2_initial"] = g2_initial.hex(" ")
        log_data["restore_mode"] = f"0x{restore_mode:02X}"
        save_log()

        if not args.yes:
            log("\nSắp gửi lệnh GHI G0 (A1 09 02) cho các mode: "
                + " ".join(f"0x{m:02X}" for m in modes))
            log("Chỉ thay byte 0; byte 1..7 giữ nguyên từ G0 đọc lại. Nhấn Enter để tiếp tục, Ctrl+C để hủy.")
            try:
                input()
            except (EOFError, KeyboardInterrupt):
                log("Hủy trước khi gửi lệnh.")
                return 130

        aborted = None
        try:
            for mode in modes:
                entry = {"mode": f"0x{mode:02X}", "started": now_utc(), "actions": []}
                log_data["per_mode"].append(entry)

                # 1. Đọc G0 hiện tại
                g0_before = control.read_g0()
                entry["g0_before"] = g0_before.hex(" ")
                log(f"\n--- Mode 0x{mode:02X}: G0 trước = {g0_before.hex(' ')}")

                # 2. Chỉ thay byte 0
                payload = bytearray(g0_before)
                payload[0] = mode
                frame = g0_write_frame(args.address, bytes(payload))
                frame_bytes = encode_frame(frame)
                entry["write_payload"] = bytes(payload).hex(" ")
                entry["write_frame"] = frame_bytes.hex(" ")
                log(f"    payload ghi: {bytes(payload).hex(' ')}")
                log(f"    frame: {frame_bytes.hex(' ')}")

                # 3. Gửi write
                control.write_g0(bytes(payload))
                entry["actions"].append("write_g0_ack")
                log("    ACK 0x51 nhận được.")

                # 4. Đọc lại xác nhận
                time.sleep(args.settle)
                g0_after = control.read_g0()
                entry["g0_after"] = g0_after.hex(" ")
                confirmed = g0_after[0] == mode
                entry["confirmed"] = confirmed
                entry["mode_readback"] = f"0x{g0_after[0]:02X}"
                log(f"    G0 sau = {g0_after.hex(' ')}  -> mode 0x{g0_after[0]:02X} "
                    f"({'OK' if confirmed else 'KHÔNG khớp - có thể PB8 override hoặc bị từ chối'})")
                if not confirmed:
                    log("    WARN: byte 0 không đổi đúng. Tiếp tục export trạng thái thực tế.")

                # 5. Export Bank 04 (+ bank 03) bằng python-zac009
                dest = outdir / f"export-mode-{mode:02X}"
                log(f"    export -> {dest}")
                manifest = export_banks(
                    reader,
                    dest,
                    source="test-all-modes live read",
                    device=transport.device.provenance(),
                )
                entry["export"] = {
                    "directory": str(dest),
                    "complete": bool(manifest.get("complete")),
                    "bank04_sha256": manifest.get("banks", {}).get("04", {}).get("sha256"),
                }
                log(f"    export complete={manifest.get('complete')}  "
                    f"bank04 sha={str(entry['export']['bank04_sha256'])[:16]}")
                if not manifest.get("complete"):
                    log("    WARN: export không đầy đủ; xem manifest.json (status failed/not_attempted).")

                # 6/7+ Ghi trạng thái liên quan (BT không query được qua USB)
                try:
                    g0_now = control.read_g0()
                    g1_now = control.read_g1()
                    g2_now = control.read_g2()
                    entry["globals_after"] = {
                        "g0": g0_now.hex(" "),
                        "g1": g1_now.hex(" "),
                        "g2": g2_now.hex(" "),
                    }
                    entry["bluetooth"] = bluetooth_note(g0_now, g1_now, g2_now)
                except (OSError, ProtocolError, TimeoutError) as exc:
                    entry["globals_after"] = {"error": f"{type(exc).__name__}: {exc}"}
                    entry["bluetooth"] = {"error": f"{type(exc).__name__}: {exc}"}
                entry["actions"].append("exported")
                save_log()

                # Chờ user test outputs
                obs = ask_observation(mode, args.no_wait)
                entry["observation"] = obs
                entry["finished"] = now_utc()
                save_log()

        except KeyboardInterrupt:
            aborted = "KeyboardInterrupt"
            log("\nBị ngắt bởi người dùng -> sẽ cố restore mode.")
        except (OSError, ProtocolError, TimeoutError, ValueError) as exc:
            aborted = f"{type(exc).__name__}: {exc}"
            log(f"\nERROR: {type(exc).__name__}: {exc}")
            log("Sẽ cố restore mode.")
        finally:
            restore_ok = False
            restore_error = None
            try:
                g0_now = control.read_g0()
                payload = bytearray(g0_now)
                payload[0] = restore_mode
                control.write_g0(bytes(payload))
                time.sleep(args.settle)
                g0_verify = control.read_g0()
                restore_ok = g0_verify[0] == restore_mode
                log(f"\nRestore: ghi mode 0x{restore_mode:02X} -> G0 = {g0_verify.hex(' ')} "
                    f"({'OK' if restore_ok else 'KHÔNG xác nhận được'})")
                restore_info = {
                    "target_mode": f"0x{restore_mode:02X}",
                    "g0_after": g0_verify.hex(" "),
                    "ok": restore_ok,
                }
            except (OSError, ProtocolError, TimeoutError) as exc:
                restore_error = f"{type(exc).__name__}: {exc}"
                restore_info = {
                    "target_mode": f"0x{restore_mode:02X}",
                    "ok": False,
                    "error": restore_error,
                }
                payload = bytearray(8)
                payload[0] = restore_mode
                log(f"\nRestore THẤT BẠI: {restore_error}")
                log("Restore thủ công sau khi mở lại thiết bị bằng frame:")
                log(f"  {encode_frame(g0_write_frame(args.address, bytes(payload))).hex(' ')}")
                log("(thay các byte 1..7 bằng G0 hiện tại nếu cần; chỉ byte 0 là mode)")
            log_data["restore"] = restore_info
            log_data["utc_finished"] = now_utc()
            if aborted:
                log_data["aborted"] = aborted
            save_log()

    log(f"\nLog: {log_file}")
    return 1 if aborted else 0


# ---------------------------------------------------------------------------
# Offline comparison report (runs after sweep, or standalone)
# ---------------------------------------------------------------------------

def read_export_bank04(directory: Path):
    """Return bank-04 bytes from a valid-ish export dir, else None."""
    manifest_path = directory / "manifest.json"
    bank_path = directory / "bank-04.bin"
    if not bank_path.exists():
        return None, None
    data = bank_path.read_bytes()
    manifest = None
    if manifest_path.exists():
        try:
            manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
        except (ValueError, OSError):
            manifest = None
    return data, manifest


def bank04_table(data: bytes):
    rows = []
    for index in range(10):
        block = data[index * BLOCK_SIZE:(index + 1) * BLOCK_SIZE]
        if len(block) != BLOCK_SIZE:
            rows.append({"channel": f"H{index + 1}", "missing": True})
            continue
        r33 = block[R33_OFF:R33_OFF + 8]
        rows.append({
            "channel": f"H{index + 1}",
            "r33": r33.hex(" "),
            "r33_lanes": [i for i, v in enumerate(r33) if v],
            "r33_values": sorted({v for v in r33 if v}),
            "r35": block[R35_OFF:R35_OFF + 8].hex(" "),
            "r35_d7": block[R35_OFF + 7],
            "r31_d0": block[R31_OFF],
            "r31_d6": block[R31_OFF + 6],
            "r32": block[R32_OFF:R32_OFF + 8].hex(" "),
            "r34_d0": block[R34_OFF],
            "r36": block[R36_OFF:R36_OFF + 8].hex(" "),
        })
    return rows


def build_comparison(outdir: Path) -> Path | None:
    exports: list[tuple[str, Path]] = []
    for mode in ALL_MODES:
        dest = outdir / f"export-mode-{mode:02X}"
        if dest.exists():
            exports.append((f"0x{mode:02X}", dest))
    if not exports:
        return None

    lines = [
        "# ZAC-009 — so sánh Bank 04 giữa các mode đã export",
        "",
        f"Tạo lúc: {now_utc()}  (bởi test-all-modes.py)",
        "",
        "Cột `r33_lanes`: chỉ số lane (0..7) có giá trị khác 0 trong r33 (0x108..0x10F).",
        "Giá trị lane quan sát được: 0x64 (100) hoặc 0x00. `r35_d7` = byte 7 của r35 (0x11F).",
        "`r31_d0` = byte 0 của r31 (0xF8); `r31_d6` = byte 6 (0xFE). `r34_d0` = byte 0 của r34 (0x110).",
        "",
    ]

    parsed = {}
    for tag, dest in exports:
        data, manifest = read_export_bank04(dest)
        if data is None or len(data) != 10 * BLOCK_SIZE:
            lines += [f"## Mode {tag}", "", f"- Thiếu/không đủ bank-04.bin trong `{dest.name}`", ""]
            continue
        ok = None if manifest is None else manifest.get("complete")
        sha = None if manifest is None else manifest.get("banks", {}).get("04", {}).get("sha256")
        rows = bank04_table(data)
        parsed[tag] = rows
        lines += [
            f"## Mode {tag} (`{dest.name}`)",
            "",
            f"- complete={ok}  bank04_sha256={sha}",
            f"- G0 sau khi đổi (từ export/manifest không chứa G0; xem test-all-modes-log.json)",
            "",
            "| Ch | r33 (8 lane) | r33_lanes | r35 (8 byte) | r35_d7 | r31_d0 | r31_d6 | r34_d0 |",
            "|---|---|---|---|---|---|---|---|",
        ]
        for row in rows:
            if row.get("missing"):
                lines.append(f"| {row['channel']} | THIẾU BLOCK | | | | | | |")
                continue
            lines.append(
                f"| {row['channel']} | `{row['r33']}` | {','.join(map(str, row['r33_lanes'])) or '-'} "
                f"| `{row['r35']}` | {row['r35_d7']} | {row['r31_d0']} | {row['r31_d6']} | {row['r34_d0']} |"
            )
        lines.append("")

    # So sánh nhanh r33 giữa các mode
    if len(parsed) >= 1:
        lines += ["## Bảng đối chiếu r33 theo channel (chỉ lane khác 0)", ""]
        header = "| Ch | " + " | ".join(parsed.keys()) + " |"
        sep = "|---|" + "---|" * len(parsed)
        lines += [header, sep]
        for idx in range(10):
            cells = []
            for tag in parsed:
                row = parsed[tag][idx]
                cells.append("-" if row.get("missing") else (",".join(map(str, row["r33_lanes"])) or "0"))
            lines.append(f"| H{idx + 1} | " + " | ".join(cells) + " |")
        lines.append("")

    report = outdir / "modes-comparison.md"
    report.write_text("\n".join(lines) + "\n", encoding="utf-8")
    return report


def cmd_compare(args) -> int:
    outdir = Path(args.outdir).resolve()
    path = build_comparison(outdir)
    if path is None:
        log(f"Không tìm thấy export-mode-XX nào trong {outdir}")
        return 1
    log(f"Đã tạo: {path}")
    return 0


# ---------------------------------------------------------------------------
# Dry run: print exact frames without opening any device
# ---------------------------------------------------------------------------

def cmd_dry_run(args) -> int:
    modes = parse_modes(args.modes)
    log("DRY RUN — không mở thiết bị, không gửi lệnh.\n")
    log("Frame đọc G0 (A2 09 02 sel 00):")
    log("  " + encode_frame(g0_read_frame(args.address)).hex(" "))
    log("Frame đọc G1/G2: " + encode_frame(Frame(0xA2, args.address, 0, 0x09, 0x05, 0)).hex(" ")
        + " / " + encode_frame(Frame(0xA2, args.address, 0, 0x09, 0x06, 0)).hex(" "))

    # G0 hiện tại minh họa = 02 00 03 00 00 00 00 00 (snapshot lịch sử) — chỉ để xem checksum
    demo_g0 = bytes.fromhex("0200030000000000")
    log("\nMINH HỌA với G0 giả định = 02 00 03 00 00 00 00 00:")
    for mode in modes:
        payload = bytearray(demo_g0)
        payload[0] = mode
        frame = encode_frame(g0_write_frame(args.address, bytes(payload)))
        log(f"  mode 0x{mode:02X}: {frame.hex(' ')}")
    log("\nGhi chú: nếu G0 đang là 04 00 03 00 00 00 00 00 thì frame cho mode 0x04 phải là:")
    log("  " + "77 77 77 EE A1 01 00 09 02 00 00 00 08 00 04 00 03 00 00 00 00 00 A4 AA")
    log("(kiểm tra không gian trước khi chạy thật)")
    for mode in modes:
        log(f"  export dir sẽ tạo: export-mode-{mode:02X}/")
    return 0


# ---------------------------------------------------------------------------
# CLI
# ---------------------------------------------------------------------------

def main(argv=None) -> int:
    parser = argparse.ArgumentParser(
        description="ZAC-009: đổi G0[0] qua các mode 0x00..0x05, export Bank 04, so sánh.",
        allow_abbrev=False,
    )
    parser.add_argument("--modes", default=",".join(f"{m:02X}" for m in ALL_MODES),
                        help="danh sách mode hex, vd 00,01,03,05 (default: tất cả)")
    parser.add_argument("--serial", help="USB serial chính xác (nếu >1 thiết bị khớp)")
    parser.add_argument("--address", type=lambda s: int(s, 16), default=0x01,
                        help="địa chỉ logic 1 byte hex (default 01)")
    parser.add_argument("--timeout", type=float, default=1.0,
                        help="timeout mỗi giao dịch giây (0.05..10, default 1.0)")
    parser.add_argument("--outdir", default=str(HERE),
                        help="thư mục chứa export-mode-XX/ (default: cạnh script)")
    parser.add_argument("--settle", type=float, default=0.8,
                        help="giây chờ sau ghi mode trước khi đọc lại (default 0.8)")
    parser.add_argument("--restore", help="mode hex để restore thay vì mode đọc lúc đầu, vd 02")
    parser.add_argument("--yes", action="store_true", help="không hỏi xác nhận trước khi gửi lệnh ghi")
    parser.add_argument("--no-wait", action="store_true", help="không chờ người dùng test outputs")
    parser.add_argument("--dry-run", action="store_true", help="chỉ in frame, không mở thiết bị")
    parser.add_argument("--compare-only", action="store_true",
                        help="chỉ tạo modes-comparison.md từ các export đã có, không mở thiết bị")
    args = parser.parse_args(argv)

    if args.restore is not None:
        args.restore = parse_modes(args.restore)[0]

    try:
        if args.dry_run:
            return cmd_dry_run(args)
        if args.compare_only:
            return cmd_compare(args)

        result = run_sweep(args)
        report = build_comparison(Path(args.outdir).resolve())
        if report:
            log(f"Báo cáo so sánh: {report}")
        return result
    except ValueError as exc:
        log(f"ERROR: {exc}")
        return 2
    except (OSError, ProtocolError, TimeoutError) as exc:
        log(f"ERROR: {type(exc).__name__}: {exc}")
        return 1


if __name__ == "__main__":
    sys.exit(main())
