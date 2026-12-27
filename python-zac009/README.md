# ZAC009 — Core SDK v0.1 + legacy read-only library/CLI

## Core SDK v0.1 (high-level `ZAC009` facade + CLI)

Python 3.10+, stdlib only. Core SDK v0.1 wraps the existing `zac009`
(frame/client/hidraw/export/analysis) and `zac009_sdk` (codecs, SafetyLayer,
MockDsp, preset) packages behind one spec-facing entry point, `zac009.core.ZAC009`,
and extends the `python3 -m zac009` CLI. Nothing is rewritten; legacy modules and
their tests keep their behavior.

- **Offline tests:** `cd python-zac009 && python3 -m unittest discover -s tests`
  → 308 tests OK (7 skipped with stdlib-only Python), no hardware opened. See
  `docs/test-report.md`.
- **Optional MCU A1 regression emulator (Unicorn):**
  `tools/mcu_a1_offline_emulator.py` + `tests/test_mcu_a1_forwarding.py`;
  setup/scope in `docs/mcu-a1-offline-emulator.md`. Requires `unicorn==2.1.4`
  in a separate venv; never touches hardware.
- **Protocol reference:** `docs/protocol-reference.md` (updated frame, command,
  record, global and codec reference).
- **Experimental evidence summary (TEST-001..TEST-008A + Master Volume):**
  `docs/experimental-evidence-summary.md`.
- **Verified / INFERRED / UNKNOWN field matrix:**
  `docs/field-evidence-matrix.md` (source of truth: `zac009.core.FIELD_EVIDENCE`).
- **Time Alignment Phase 2 runtime evidence (functional delay `VERIFIED_RUNTIME` on
  H3; encoding `INFERRED`):** `docs/time-alignment-runtime-evidence.md`
  (logs/observations: `docs/time-alignment-runtime-logs.csv`,
  `docs/time-alignment-runtime-observations.csv`).
- **Polarity runtime evidence (H3, `output.polarity` `VERIFIED_RUNTIME` for raw
  0/1 Normal/Reverse; other values/outputs `UNKNOWN`):**
  `docs/polarity-runtime-evidence.md` (prep/transaction log:
  `docs/polarity-runtime-prep.md`; static analysis:
  `docs/polarity-phase-analysis.md`, `docs/polarity-phase-candidates.csv`).
- **Input Source read-only backlog + pending hardware validation:**
  `docs/input-source-backlog.md`.
- **Runnable offline examples:** `examples/01_read_status.py`,
  `examples/02_dry_run_changes.py`, `examples/03_mock_apply_rollback.py`,
  `examples/04_cli_walkthrough.sh` (see `examples/README.md`).

### Python quick start (offline mock — no hardware)

```python
import sys
sys.path.insert(0, 'python-zac009')   # or run from python-zac009/

from zac009 import ZAC009

with ZAC009.mock() as dsp:            # in-memory MockDsp; never opens USB/HID
    print(dsp.info())
    print(dsp.status())               # globals G0/G1/G2 + master volume + source view

    ch = dsp.channel(8)               # public H8 -> internal Bank04 block 7
    print(ch.read())                  # enable/gain/crossover/routing + evidence labels
    print(ch.get_eq(19))              # EQ band 0..30

    # dry-run by default: returns the planned byte diff, sends no write frame
    ch.set_gain(-6.0)
    ch.set_enabled(False)
    ch.set_polarity(True)             # dry-run r31+1: 0=Normal, 1=Reverse (H3 verified)
    print(ch.get_polarity())          # H3 A/B/A VERIFIED_RUNTIME for 0/1 only
    ch.set_time_alignment(raw=10)     # dry-run; H3-tested safe value (0/5/10/20 default)
    print(ch.get_time_alignment())    # functional VERIFIED_RUNTIME; encoding INFERRED
    ch.set_crossover(hpf_hz=60, lpf_hz=16000)
    ch.set_routing([0, 2])
    ch.set_eq(19, gain_db=-3.0)       # dry-run; 775/1250 Hz tested on H3 r17 only
    print(ch.get_eq_typed(19))        # typed PEQBand; preserves pad bytes +6..+7
    from zac009_sdk import PEQBandUpdate, peq_response_delta_db
    ch.set_eq_typed(19, PEQBandUpdate(gain_db=-6.0))  # dry-run by default
    print(peq_response_delta_db([500, 775, 1250, 2000], center_a_hz=775,
                                center_b_hz=1250, gain_db=-6.0, bandwidth_raw=112))

    print(dsp.master_volume())        # G1[0..1]; TEST-009 window raw 48..66 (H8 only)
    print(dsp.source.read_raw())      # read-only G0 bytes; no switching API
    print(dsp.source.get_status())    # source label is UNKNOWN
```

A real write is deliberately hard to reach: it requires
`ZAC009(..., experimental=True, risk_acknowledged=True)` **and**
`dry_run=False, confirm=True`, and then goes through `SafetyLayer` (full
Bank04+globals backup, baseline assert, one write, readback, byte diff confined
to the record, rollback on unexpected diff). No factory reset, firmware update,
mode switch, source switch, global write or Bank03 write exists in Core SDK v0.1.

### Real device (bench only — never run in the offline test suite)

```python
from zac009 import ZAC009

with ZAC009.connect(serial='EXACT-SERIAL', address=0x01, timeout=1.0) as dsp:
    assert dsp.version == 'MLPH-EV1.03'
    print(dsp.status())
    print(dsp.channel(8).get_gain())
```

`connect()` opens the real USB HID device (VID:PID `0483:5750`, `bcdDevice 0200`,
`Audio_Equipment`, serial match required when ambiguous). Do not run it while
the vendor app or another client is open. The offline suite and the examples use
only `ZAC009.mock()`.

### Indexing convention

| Public | Internal |
|---|---|
| channel `1..10` or `'H1'..'H10'` | Bank04 block `0..9` (`public − 1`); block `10` rejected |
| routing lane | `0..7` (only `0x00` off / `0x64` on accepted) |
| EQ band / record | `0..30` (`r00..r30`) |
| Bank04 record | `0..36` (`r00..r36`) |

### Verified windows in v0.1 (do not widen in docs or tests)

- Output enable `r31+0`: `0x00`/`0x01`, TEST-008A, H8 only.
- Output polarity `r31+1`: `0x00` Normal / `0x01` Reverse on H3 only
  (A/B/A 2026-12-26: write/readback verified, operator observed waveform
  inversion and 1 kHz sine burst opposite polarity with no observable extra
  delay, restore verified); other values, other outputs, continuous
  phase/degrees and EEPROM persistence `UNKNOWN`; `set_polarity` accepts bool
  only; no quantitative phase/amplitude claim.
- Output gain `r31+2..3`: raw `480..600` (−12.0..0.0 dB), TEST-006, H8 only;
  out-of-window values raise `ValidationError`.
- Master Volume `G1[0..1]`: read-only; TEST-009, H8 only, raw 48..66 measured
  (raw 66 = 0 dB; `raw − 66` approximation, absolute deviation up to 0.32 dB at
  raw 48; per-step slope deviation ≤ 0.06 dB/step); whole range and all-output
  effect `UNKNOWN`.
- Crossover `r32+0..1`/`+4..5`: HPF/LPF Hz 1..20000, TEST-001/TEST-002, H8 only;
  filter-code bytes preserved by RMW; no dB/oct slope claim.
- Routing `r33`: lanes `0..7`, values `0x00`/`0x64` only, TEST-004/TEST-005, H8
  only; lane semantics `INFERRED` from listening.
- PEQ `r00..r30`: field functionality (`eq.freq`/`eq.gain`/`eq.bandwidth`) is
  `VERIFIED_RUNTIME` only on **H3 Bank04 block2 record r17** for tested values:
  frequency raw `775`/`1250` Hz (TEST-013), gain raw `593`/`540`
  (TEST-010/012/013), bandwidth raw `112`/`224` (TEST-012). Numerical encodings
  are `INFERRED`: frequency raw u16 LE as Hz; gain `db = raw*0.1 − 60.0`
  (raw 600 ≈ 0 dB); bandwidth octave candidate `oct = raw*0.01 + 0.05`
  (raw 112 → 1.17 Oct, raw 224 → 2.29 Oct; direct `Q=raw/100` contradicted).
  All 310 bands/channels are **not** independently verified; u16 transport
  range `0..65535` is not a hardware operating range; documented/static ISO
  candidate `20..20000` Hz is not all runtime-verified. `get_eq_typed` /
  `set_eq_typed` use `PEQBand`/`PEQSettings`/`PEQBandUpdate`, dry-run default,
  and RMW preserves unknown `+6..7` and unrelated records. `r31[6]` is **not**
  an EQ bypass/enable (`UNKNOWN` semantics, TEST-011). Offline nominal response
  calculator: `zac009_sdk.peq_response` (RBJ peaking, octave→Q, assumed
  `fs=48000` Hz; model assumptions, not calibrated fact).
- Time Alignment `r31+4..5`: functional per-output delay on **H3** is `VERIFIED_RUNTIME`
  for tested raw `0/5/10/20` (including raw 20 burst and raw 0 restore); numeric encoding
  `delay_seconds = raw / 48000` (20.833 µs/unit) is `INFERRED`. Internal DSP sample rate,
  maximum supported delay and EEPROM persistence are **not** independently verified;
  independent burst repeatability pending. Default `set_time_alignment(...)` accepts only
  the verified safe values `0/5/10/20` (H3-tested), not the u16 transport range
  `0..65535`; `allow_unverified=True` is an explicit override.
- `UNKNOWN` and preserved by RMW: EQ on/off, EQ preset
  index, r32 type/slope codes (`r32+3` is `INFERRED` from TEST-003 user
  follow-up), r34/r35/r36, G0 unknown bytes, G1 unknown bytes, G2, Bank03.

**Persistence caveat:** slot-0 writes may be flushed to EEPROM asynchronously by
the firmware; a RAM readback does not prove persistence (`persisted_verified`
stays `False`).

### CLI (Core SDK v0.1)

Connection options (`--mock`, `--mock-bank`, `--mock-log`, `--serial`,
`--address`, `--timeout`, `--json`) are accepted before or after the subcommand.
Mutating commands are dry-run by default and print the planned byte diff; a real
write needs `--apply` **and** `--confirm` (or an interactive TTY `APPLY` prompt).

```bash
cd python-zac009

# offline mock walkthrough (never opens hardware)
python3 -m zac009 --mock info
python3 -m zac009 --mock status
python3 -m zac009 --mock source
mkdir -p ./backups
python3 -m zac009 --mock backup ./backups
python3 -m zac009 --mock channel 8 show
python3 -m zac009 --mock channel 8 gain --db -6            # dry-run (default)
python3 -m zac009 --mock channel 8 mute --dry-run
python3 -m zac009 --mock channel 8 crossover --hpf 60 --lpf 16000
python3 -m zac009 --mock channel 8 routing --lanes 0,2
python3 -m zac009 --mock channel 8 eq 19 --db -3 --freq 1600
python3 -m zac009 --mock rollback ./backups/bank-04.bin    # dry-run plan

# real device: bench only, explicit confirmation required
python3 -m zac009 info --serial EXACT-SERIAL
python3 -m zac009 channel 8 gain --db -6 --serial EXACT-SERIAL            # dry-run
python3 -m zac009 channel 8 gain --db -6 --apply --confirm --serial EXACT-SERIAL
```

Not available in Core SDK v0.1: factory reset, firmware update, mode switch,
source switching, global (G0/G1/G2) writes, Bank03 writes. Legacy read-only
commands (`version`, `export`, `analyze`, `inspect`) are unchanged and documented
below.

---

## Legacy read-only library/CLI (v0 baseline; unchanged semantics)

Python 3.10+, chỉ dùng thư viện chuẩn. `zac009.frame`, `zac009.client`, `zac009.export` và `zac009.analysis` tách khỏi lớp truyền Linux. Thêm thư mục dự án vào `PYTHONPATH` hoặc chạy từ thư mục này; không cần cài gói.

Phạm vi: chỉ `A2/09/04` và các block RAM hiện hành đã đối chiếu tĩnh của `A2/03`, `A2/04` với offset 9 = `77`, slot = 0. Không có đường gửi khung tùy ý qua CLI/API client, không truy vấn preset lưu, không CC/handshake, ghi/apply/save/update, retry hoặc quét địa chỉ. Codec thuần và lớp vận chuyển là primitive riêng, không phải API chính sách; dùng `ReadOnlyClient` cho I/O.

Chủ thiết bị báo `A2/09/04` trả `MLPH-EV1.03` khớp fixture tĩnh. Không có một giao dịch HID thật nào trong lần triển khai này. Tất cả trả lời bank trong test là dữ liệu tổng hợp, không phải capture. Phiên bản đúng là điều kiện cần (không phải chứng thực thiết bị hay bảo đảm mọi unit cùng phiên bản có cùng firmware).

## Dùng ngoại tuyến / bàn giao vận hành

    python3 -m unittest discover -s tests -v
    python3 -m zac009 --help
    python3 -m zac009 analyze ./export-01 --output ./records.json
    python3 -m zac009 analyze ./export-01 --firmware ../input/flash_64k.bin --output ./records-vs-static.json
    python3 -m zac009 inspect ./export-01 --firmware ../input/flash_64k.bin
    python3 -m zac009 inspect ./export-01 --firmware ../input/flash_64k.bin --format json --output ./dsp.json

Chỉ cho người điều phối sau kiểm tra thiết bị độc lập; các ví dụ sau thực sự gửi HID nếu chạy:

    python3 -m zac009 version --serial SERIAL-CHÍNH-XÁC
    python3 -m zac009 export --serial SERIAL-CHÍNH-XÁC --address 01 --timeout 1 ./export-01

Bỏ `--serial` chỉ khi có đúng một match. `--address` là đúng một byte hex đã biết; mặc định `01` từ startup/fixture, không suy ra địa chỉ thực tế trên máy khác. Linux chọn `/sys/class/hidraw` theo VID/PID `0483:5750`, `bcdDevice=0200`, `Audio_Equipment`, interface 00, descriptor USB device/config (bao gồm interrupt IN `82`, OUT `01`) và report descriptor 33 byte so sánh từng byte. `--serial` so khớp chính xác. Đường node được tra lại khi mở; không chọn đại khi trùng. Cần quyền đọc/ghi node cho báo cáo Output qua interrupt; không thực hiện GET_REPORT/SET_REPORT, firmware write hay ghi cấu hình. Đóng phần mềm của hãng và mọi client khác trước khi chạy. `flock` chỉ phối hợp chương trình cùng tuân thủ, không chặn chương trình ngoài.

    from zac009 import ReadOnlyClient
    from zac009.hidraw import Hidraw

    with Hidraw(serial='SERIAL-CHÍNH-XÁC') as hid:
        reader = ReadOnlyClient(hid, address=0x01, timeout=1)
        assert reader.read_version() == b'MLPH-EV1.03'
        block = reader.read_block(0x03, 0)  # bytes; chưa gán ngữ nghĩa DSP

Mỗi giao dịch dùng chung một deadline monotonic cho gửi và nhận; 0,05–10 giây/giao dịch, một yêu cầu đang chờ, không resync, không nuốt frame lạ, không retry. Phản hồi phải là `53`, echo đúng cả byte 5–11, length cố định, XOR/terminator đúng, report cuối chỉ padding zero. Linux đọc đúng 64 byte dữ liệu không Report ID (buffer I/O 65 để phát hiện report dài sai); chỉ `os.write` được thêm byte 0 giả ở đầu. Nếu syscall đang nằm trong kernel khi hết hạn, không thể hủy/tuyên bố chưa gửi; worker giữ fd cho tới khi syscall xong, caller hết chờ theo deadline, phiên bị khóa và không gửi tiếp. Khi có lỗi, đóng transport; không chia sẻ phiên với phần mềm khác. Lỗi thời hạn/định dạng cũng có thể là kết quả của traffic đồng thời hoặc ngắt kết nối.

## Export / phân tích

`export` tạo thư mục mới (parent đã tồn tại), không ghi đè. Bản đầy đủ: `bank-03.bin` 1.440 byte, `bank-04.bin` 2.960 byte, `all-banks.bin` 4.400 byte. Đây là byte payload đúng như client nhận và kiểm, không có header/padding và không đổi endian. `manifest.json` ghi nguồn, USB identity cho CLI live, kết quả phiên bản, địa chỉ, slot, bằng chứng tĩnh, cỡ và SHA-256 từng file/block, offset logic/offset file/VA RAM, `complete`, và `failed` / `not_attempted`. Nếu lỗi, chỉ nối block đã kiểm theo thứ tự: không đệm các vùng thiếu, không hợp thức hóa fragment. CLI trả 1 nếu export không đầy đủ; lỗi tra hoặc mở thiết bị chưa phải giao dịch và không tạo manifest. Không phải snapshot nguyên tử: RAM có thể thay đổi giữa các yêu cầu.

`analyze` không mở USB. Kiểm byte theo metadata và hash (kiểm nhất quán, không xác thực nguồn), rồi trình bày từng lát 8 byte, cả record cuối; không suy ra rằng mọi record được firmware gửi xuống DSP. `--firmware` tùy chọn: chỉ nhận bản 64 KiB khớp SHA-256 đã ghim, không thực thi ảnh. So sánh byte với template fallback từ bảng con trỏ đã chứng minh; khác biệt không có nghĩa preset hỏng và trùng không chứng minh trạng thái startup/EEPROM. Mọi cách gán gain/mute/EQ/crossover/delay/routing vẫn là ứng viên chưa xác minh; công cụ không gán các nhãn đó.

`inspect` chỉ đọc export có sẵn và dùng đúng bộ kiểm manifest/hash của `analyze`. Chế độ text mặc định; JSON schema `zac009-dsp-inspector-v1` có byte gốc, offset trong record/khối/file, VA RAM và flash, cách đọc số nguyên, độ tin cậy ngữ nghĩa và địa chỉ bằng chứng. `EQ-like`, `crossover-like` và `routing/mixing-like` là giả thuyết theo cấu trúc trên đúng target; không quy đổi đơn vị, polarity hay enum. `predicted_payload_hex_if_applied` là dự đoán payload USART2 từ phân tích tĩnh, không phải capture hay yêu cầu gửi. Không cần kết nối thiết bị để chạy.

Export thiếu nhưng nhất quán vẫn đọc được (exit 0, `complete: false`); block `failed`/`not_attempted` có runtime `null`, không thay bằng zero hay template. Có flash thì template của block thiếu vẫn hiển thị riêng. Lỗi kiểm tra trả exit 1. `--output` chỉ tạo file mới ngoài thư mục export; không dùng tùy chọn này nếu muốn in stdout.

Đối chiếu lệnh, biên khối, chiều dài và địa chỉ lệnh: xem `EVIDENCE.md`.
