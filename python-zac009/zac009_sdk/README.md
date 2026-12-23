# `zac009_sdk` — ZAC-009 DSP Parameter SDK (offline-first)

Python 3.10+ stdlib only. Package này bọc thư viện `zac009` (frame/client) và
thêm domain model, Experimental Mode gate, Safety Layer, Mock DSP và test plan.

> **Không phải bằng chứng DSP.** `MockDsp` chỉ mô phỏng giao thức/trạng thái.
> Không có code nào mở USB HID/serial thật. Mọi field unverified mặc định
> read-only; ghi phải qua `experimental=True` + `risk_acknowledged=True` +
> `SafetyLayer`.

## Chạy test offline

```bash
cd python-zac009
python3 -m unittest discover tests -v
```

## Ví dụ đọc/ghi trên Mock (mô phỏng, không chạm thiết bị)

```python
from pathlib import Path
from zac009_sdk import MockDsp, MockTransport, SafetyLayer, RoutingMatrix

baseline = Path('preset-mode4/bank-04.bin').read_bytes()   # mode 04, 10 x 296 B
device = MockDsp(bank04=baseline)
transport = MockTransport(device)

# Đọc luôn được
version = transport.read_version()                         # b'MLPH-EV1.03'
block7 = transport.read_block(4, 7)
row = RoutingMatrix(baseline).row(7)                       # r33 block 7
print(row.record.hex(), row.lanes[0].display)              # 6464... 100%

# Ghi chỉ qua Experimental Mode + Safety Layer
layer = SafetyLayer(transport, experimental=True,
                    risk_acknowledged=True,
                    allow_experimental_values=True)        # cần cho r33 0x32
backup = layer.backup()
payload = bytes.fromhex('32 64 64 64 64 64 64 64')        # lane 0 = 50%
result = layer.write_record(block=7, record=33, payload=payload,
                            backup=backup,
                            expected_old_record=row.record)
print(result['status'])                                    # 'verified' (mô phỏng)
print(result['persisted_verified'])                        # False — EEPROM async
device.flush_eeprom()                                      # mô phỏng commit
```

Không truyền `experimental=True` → `ExperimentalGateError`; thiếu
`risk_acknowledged=True` → `ExperimentalGateError`; r33 `0x32` không có flag →
`SafetyViolation`. Không có gửi frame nào khi gate fail.

## Decode / patch thuần (không I/O)

```python
from zac009_sdk import PEQBlock, decode_output, decode_r32, patch_r31, patch_r33

block = PEQBlock(block7)
b18 = block.read_band(18)
print(b18.freq.raw, b18.gain.raw, b18.gain.display, b18.gain.confidence)

# Pure encode: chỉ sửa byte liên quan, giữ pad/byte khác; cùng giá trị -> identical
new = patch_r31(bytes.fromhex('0100580200000006'), 'level', 480)
assert new.hex() == '0100e00100000006'
```

Ghi có kiểm soát qua object:

```python
from zac009_sdk import PEQBlock, OutputControl, CrossoverControl

peq = PEQBlock(block7, experimental=True, risk_acknowledged=True)
new_block = peq.patch(18, 'freq', 1000)      # 'e803' + giữ nguyên phần còn lại
out = OutputControl(block7, experimental=True, risk_acknowledged=True)
print(out.set_level(570)[248:256].hex())     # 01003a0200000006
xo = CrossoverControl(block7, experimental=True, risk_acknowledged=True)
print(xo.set_hpf_freq(120)[256:264].hex())   # 78000001803e0001
```

## Time hypothesis (`time_alignment`)

```python
from zac009_sdk import decode_ms, encode_raw, ms_to_cm

assert decode_ms(0) == 0.0 and decode_ms(99) == 9.9 and decode_ms(100) == 10.0
assert encode_raw(1.0) == 10 and encode_raw(2.0) == 20
assert ms_to_cm(1.0) == 34.3   # 343 m/s @ 20 C, hypothesis
```

## Preset backup / diff / rollback (pure)

```python
from zac009_sdk import preset as sp

backup = sp.make_backup(baseline, source='unit-test')
print(backup.sha256, len(backup.block_sha256))
changes = sp.diff_banks(baseline, modified_bank)
restored = sp.restore_from_backup(modified_bank, baseline)
```

## Mock CLI

```bash
cd python-zac009
python3 -m zac009_sdk.mock_dsp --json --preset ../preset-mode4/bank-04.bin
python3 -m zac009_sdk.mock_dsp --preset ../preset-mode4/bank-04.bin --log-jsonl /tmp/mock.jsonl
```

CLI chỉ mô phỏng, không mở thiết bị; kết quả JSON có `"mock": true` và cảnh báo
không phải bằng chứng DSP.

## Cấu trúc module

- `metadata.py` — `ParameterMap`, `ParamMeta`, `ParamValue`, confidence chuẩn hoá,
  gate `require_write_permission`.
- `peq.py`, `output.py`, `routing.py`, `crossover.py`, `time_alignment.py`,
  `globals.py` — decode/encode + gated control theo field.
- `preset.py` — backup/export/import/diff/rollback thuần.
- `transport.py` — `DspTransport`, `ReportTransport`, `HidrawTransport` (bọc
  client có sẵn, không tự mở thiết bị).
- `safety.py` — `SafetyLayer`, validate target/payload, backup/baseline verify,
  readback diff, rollback, `diagnostic_read_bank03_raw`.
- `experiments.py` — 8 test plans máy đọc + exact byte diff generator.
- `mock_dsp.py` — `MockDsp`, `MockTransport`, fault injection, protocol log, CLI.
- `errors.py` — exception hierarchy.

Xem thêm: `sdk-architecture.md`, `experimental-test-plan.md`,
`gui-architecture.md`, `phase2-test-report.md` (trong workspace root).
