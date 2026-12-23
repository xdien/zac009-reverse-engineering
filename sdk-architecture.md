# ZAC-009 DSP SDK — Architecture & Safety Model (Phase 2)

**Phạm vi:** offline SDK cho ZAC-009 `/ MLPH-EV1.03`, package
`python-zac009/zac009_sdk/` (Python stdlib, không thêm dependency mạng).
Không mở `/dev/hidraw*`, không UART/COM, không gửi lệnh tới amp thật.
`MockDsp` chỉ mô phỏng giao thức/trạng thái; **không phải bằng chứng xử lý
âm thanh của DSP**.

> Trạng thái bằng chứng: layout block/record là **verified-static**; hầu hết
> ngữ nghĩa âm thanh (gain dB, time ms, Q, lane routing, r31 polarity/EQ,
> r34/r35) là **unverified-peer** / **unverified-data**. Task-5 cung cấp
> evidence **verified-static trên DCP680** (không phải ZAC); SDK không nâng
> confidence cho ZAC.

---

## 1. Sơ đồ lớp

```
GUI / CLI / tests
        │  (không biết transport cụ thể)
        ▼
Transport interface (transport.py)
  DspTransport: read_version / read_block / write_record / read_globals
  ReportTransport: write_report / read_report  (khớp zac009.client)
        │
        ├── HidrawTransport(client)  — bọc client hiện có, KHÔNG tự mở thiết bị
        └── MockTransport(device)    — in-memory, dùng với zac009.Client
        ▼
SafetyLayer (safety.py)
  validate → backup → verify baseline → write → ACK/echo/checksum
  → readback → binary diff → rollback / RECOVERY_REQUIRED
        ▼
Domain modules (pure decode/encode + gated patch)
  metadata.py / peq.py / output.py / routing.py / crossover.py
  time_alignment.py / globals.py / preset.py
        ▼
parameter-map.json  (nguồn evidence/confidence)
```

Không có module nào trong `zac009_sdk/` gọi `os.open`, `/dev/hidraw`, serial
hay mở thiết bị. `HidrawTransport` chỉ nhận một client đã được operator tạo
sẵn; test quét source để đảm bảo không có đường mở thiết bị thật.

---

## 2. Modules & API

| Module | Vai trò | API chính |
|---|---|---|
| `metadata.py` | Load `parameter-map.json`; chuẩn hoá confidence; `ParamValue` raw/physical/display; `ParamMeta`; gate mặc định read-only | `ParameterMap`, `ParamMeta`, `ParamValue`, `normalize_confidence`, `require_write_permission`, `validate_range` |
| `peq.py` | 31 band × 10 block, r00..r30 8 B | `decode_band`, `patch_record`, `patch_block`, `PEQBlock` (read/patch), `gain_raw_to_db` (hypothesis), `gain_db_to_raw` |
| `output.py` | r31 enable/polarity/level/time/eq_on/eq_preset | `decode_output`, `patch_r31`, `OutputControl` (`set_polarity`/`set_eq_on`/`set_eq_preset`; legacy `flag6`/`ver7` aliases), `OutputLevel`, `POLARITY_LABELS`, `EQ_ON_LABELS` |
| `routing.py` | r33 8 lane × 10 output | `decode_r33`, `decode_lane`, `patch_r33`, `route_pattern`, `RoutingMatrix` (rows/set_lane/apply_to_bank) |
| `crossover.py` | r32 HPF/LPF freq/type/slope + DCP enum/sanitize candidates | `decode_r32`, `patch_r32`, `CrossoverControl`, `dcp_sanitize_candidate`, `type_label`, `hpf_slope_label`, `lpf_slope_label`, `TYPE_CANDIDATES`, `HPF_SLOPE_CANDIDATES`, `LPF_SLOPE_MODE0_CANDIDATES`, `LPF_SLOPE_MODE1_CANDIDATES` |
| `time_alignment.py` | DCP680 time formula + UI clamp candidate | `decode_ms`, `encode_raw`, `decode_time`, `encode_time`, `ms_to_cm`, `cm_to_ms`, `patch_r31_time`, `clamp_ui_raw_candidate`, `UI_MAX_RAW`, `MAX_UI_MS` |
| `globals.py` | G0/G1/G2 3×8 B | `decode_g0/g1/g2/globals`, `patch_g0/g1/g2`, `G0Control/G1Control/G2Control` |
| `preset.py` | Backup/export/import/diff/rollback (pure) | `make_backup`, `write_backup`, `export_preset`, `import_preset`, `diff_banks`, `diff_records`, `diff_blocks`, `plan_rollback`, `restore_from_backup` |
| `transport.py` | Transport abstraction | `DspTransport`, `ReportTransport`, `HidrawTransport` |
| `safety.py` | Gate/validation/backup/verified write/rollback | `SafetyLayer`, `BackupSnapshot`, `validate_write_target`, `validate_payload_policy`, `diagnostic_read_bank03_raw`, `verify_backup_integrity` |
| `experiments.py` | 8 test plans máy đọc + exact diff | `build_plan`, `validate_plan`, `REQUIRED_SECTIONS` |
| `mock_dsp.py` | Mock device + report transport + CLI | `MockDsp`, `MockTransport`, `python3 -m zac009_sdk.mock_dsp` |
| `errors.py` | Exception hierarchy | `SDKError`, `ReadOnlyParameterError`, `ExperimentalGateError`, `SafetyViolation`, `BackupMismatchError`, `UnexpectedDiffError`, `RecoveryRequiredError`, `FaultedSessionError`, `Bank03ControlError` |

### 2.1 Raw / physical / display tách bạch

`ParamValue(raw, physical, display, confidence, hypothesis, unit)`:
- `eq.gain` raw 600 → physical `0.0` dB → display `'0.0 dB'` theo DCP hypothesis
  `raw*0.1 − 60.0` (`confidence='unverified-peer'`, ZAC chưa live-verify).
- `r31.level` raw 600 → `OutputLevel`: physical panel `60.0`, display `'60.0'`,
  thêm `gain_db_hypothesis=0.0` / `'0.0 dB'` (candidate).
- `r31.polarity` byte1 raw 0 → `'Pol+'`, raw 1 → `'Pol-'` (DCP static
  `0x4b4620` candidate; ZAC unverified-peer). **Byte 6 is not polarity.**
- `r31.eq_on` byte6 raw 0/1 → `'EQ Off'`/`'EQ On'`; `r31.eq_preset` byte7 →
  preset index candidate (ZAC observed 6; DCP default 0 writable).
- `r31.time` raw 10 → `1.0 ms` theo DCP formatter verified-static
  `raw<100 → raw*0.1`; `raw≥100 → (raw−100)+10.0 = raw−90`; 99→9.9,
  100→10.0, 101→11.0, 420→330.0; UI clamp `[0,960]` candidate
  (`clamp_ui_raw_candidate`, `UI_MAX_RAW=960`), setter không clamp, không có
  parser ms→raw. `ms_to_cm` dùng 343 m/s @20 °C (hypothesis).
- `r32` type: `0=Link_Ril`, `1=Bessel`, `2=Butter_W`; HPF slope `0=6dB/Oct`,
  `1=12dB/Oct`; LPF slope mode-dependent but mode `obj+0x840` absent from the
  8-byte record ⇒ physical label `None` / `display='... mode unknown'`.
  All labels remain `unverified-peer` for ZAC.
- `r33` lane raw 0x64 → physical `100.0`, display `'100%'` (candidate).

Mọi `ParamMeta` có `confidence` ∈ `{verified-static, verified-dynamic-offline,
unverified-data, unverified-peer}`, `evidence`, `hypothesis`,
`layout_confidence`, `default_read_only=True`, `experimental_required=True`,
`risk_ack_required` (true cho unverified). Không có `verified-dynamic-offline`
nào được tạo vì không chạy dynamic.

### 2.2 RMW & round-trip

- `patch_record(old8, field, value)` / `patch_r31` / `patch_r32` / `patch_r33` /
  `patch_g0/g1/patch_g2`: nhận record gốc, validate range, chỉ sửa byte liên quan,
  giữ nguyên pad/byte khác. Patching cùng giá trị trả về byte-identical.
- `PEQBlock`, `OutputControl`, `CrossoverControl`, `G0/G1/G2Control`,
  `RoutingMatrix`: decode luôn được; setter yêu cầu `experimental=True` (và
  `risk_acknowledged=True` cho field unverified) — nếu thiếu raise
  `ExperimentalGateError` trước khi trả record mới.
- Không có API write Bank03; `diagnostic_read_bank03_raw` trả metadata
  `audio_control=False`, `excluded_from_default_pipeline=True`,
  `confidence='unverified-data'`, evidence, không được dùng trong pipeline mặc định.
- **DCP sanitize candidate** (`dcp_sanitize_candidate(record)`): pure helper
  (8B r32 hoặc 296B block) áp `hpf_freq<1000→1000`, `lpf_freq < hpf_freq`
  (strict) → `20000`, chỉ HPF slope `7→6`; **không** clamp type/LPF slope 7
  (OFF valid), **không auto-apply** trong `patch_r32`/`CrossoverControl`.
- **r34/r35**: chỉ decode/metadata `unverified-data`; `parameter-map.json` thêm
  `dcp_semantics_candidate`/`dcp_evidence`/`mismatch` (DCP labels medium
  confidence, no scale) nhưng ZAC values khác DCP defaults ⇒ không map ZAC
  r34/r35 sang Threshold/Ratio/Level/At.Time/Re.Time.

---

## 3. Safety Layer — luồng write

`SafetyLayer(transport, experimental=False, risk_acknowledged=False,
allow_experimental_values=False, expected_version=b'MLPH-EV1.03')`

1. **Gate mặc định deny.** Thiếu `experimental=True` → `ExperimentalGateError`;
   thiếu `risk_acknowledged=True` cho field unverified → `ExperimentalGateError`.
   Không backup/gửi gì khi gate fail (test chứng minh `sent_reports == []`).
2. **Validate target trước I/O.** `validate_write_target`:
   - chỉ `group=4` (Bank04); `group=3` → `Bank03ControlError`; group khác →
     `SafetyViolation`
   - `slot=0`; `block 0..9`; `record 0..0x24`; payload đúng 8 byte
   - r33 value policy: mặc định `{0x00, 0x64}`; `0x32`/0..100 chỉ khi
     `allow_experimental_values=True` (Experimental path đã review)
   - không bao giờ gửi block≥10 hay đường UART1 bug.
3. **Backup trước khi ghi.** Đọc version `MLPH-EV1.03`, toàn bộ 10×296 B Bank04,
   G0/G1/G2 (`A2/09/02,05,06`) nếu transport hỗ trợ; tạo `BackupSnapshot` gồm raw,
   SHA-256 bank, SHA-256 từng block, version, globals raw, mode (G0[0]), metadata
   timestamp/address/label. `verify_backup_integrity` kiểm SHA.
4. **Verify baseline — không chỉ version/mode.** `assert_baseline(backup)` đọc
   lại version + toàn Bank04 + globals và so khớp chính xác với snapshot (hash/diff).
   Nếu live state drift → `BackupMismatchError`, không gửi write. Có thể truyền
   `expected_old_record` để kiểm record cũ chính xác.
5. **Ghi 1 record.** Gọi transport `write_record(4, block, record, payload)`.
   Transport/client kiểm:
   - frame `A1 04 <block> <record> 00 00 08 00 <payload> <xor> AA`
   - ACK `0x51` + echo 7 byte khớp (address, slot, group, block, record, 00 00)
   - length = 0, terminator `0xAA`, XOR đúng, padding zero.
   Lỗi bất kỳ (timeout/NACK/echo/checksum/terminator/disconnect) → **không retry**;
   `SafetyLayer._faulted=True`; re-raise lỗi gốc; lần gọi sau bị
   `FaultedSessionError` cho tới khi reset session/đọc lại.
6. **Readback + binary diff.** Đọc lại block; expected block = old block với đúng
   8 byte record thay bằng payload. Diff phải chỉ nằm trong record đó; nếu
   readback fail → `FaultedSessionError`.
7. **Unexpected diff → rollback.** Nếu diff ngoài dự kiến: tự ghi lại record gốc
   từ backup (một lần, không retry), đọc lại verify block = backup block.
   - Rollback OK → raise `UnexpectedDiffError`, `last_result.status =
     'unexpected_diff_rolled_back'`, `rolled_back=True`.
   - Rollback fail → `_recovery_required=True`, `_faulted=True`, raise
     `RecoveryRequiredError`.
8. **`rollback(backup, blocks=None)`** đọc từng block, tìm record khác backup,
   ghi lại đúng record gốc (chỉ record khác), verify readback, cuối cùng đọc lại
   và diff-zero. Fail → `RecoveryRequiredError`.
9. **Recovery plan.** `recovery_plan(backup)` liệt kê: không gửi lệnh mù/không
   retry; reset session; verify version; đọc toàn Bank04 + diff backup; nếu chỉ
   record dự kiến khác → rollback; nếu diff lạ → dừng/điều tra offline; nhắc
   EEPROM flush bất đồng bộ.

### 3.1 EEPROM flush bất đồng bộ (mô phỏng & giới hạn)

- Ghi `A1 04 ...` cập nhật **RAM/active preset ngay** (âm thanh đổi ngay), đánh
  dirty mask block; EEPROM commit **sau** (async flush).
- Readback qua `A2 04` đọc RAM → **không chứng minh đã persist**. SDK đặt
  `persisted_verified=False` kèm `persistence_note` trong mọi kết quả.
- Mất nguồn trước flush có thể mất thay đổi; rollback cần chờ/verify persist
  (Phase 2 **không** live-test điều này). `MockDsp` mô phỏng:
  `pending_flush`/`dirty_mask`, `flush_eeprom()`, `reload_from_eeprom()`; test chứng
  minh reload trước flush mất thay đổi, sau flush giữ.

### 3.2 Không mô phỏng bug firmware

`MockDsp` từ chối `block >= 10`, `record >= 37`, `N != 8`, group 3 writes,
slot != 0 với error `0x52`; không expose block 10/23 hay path UART1 bug. Safety
Layer cũng reject trước khi gửi. SDK không thử/khai thác bug firmware.

---

## 4. Mock DSP

`python3 -m zac009_sdk.mock_dsp [--json] [--preset preset-mode4/bank-04.bin]
[--log-jsonl out.jsonl]` — CLI offline, deterministic, không mở thiết bị.

- Report-level transport: dùng được trực tiếp với `zac009.ReadOnlyClient` /
  `zac009.Client` (fixture version `A2/09/04` trả đúng bytes
  `77 77 77 EE 53 01 00 09 04 00 00 00 0B 00 4D 4C 50 48 2D 45 56 31 2E 30 33 6F AA`).
- Hỗ trợ: `A2/09/04` version; `A2/09/02,05,06` G0/G1/G2; `A2/04 block 77`
  10×296; `A2/03 block 77` 5×288 (diagnostic); `A1/04` single 8-byte record
  (0..9, record 0..36) → RAM + dirty mask + ACK `0x51` echo đúng; `A1/09/02,05,06`
  globals (mô phỏng gate serializer byte0=0 khi G1 gate=0); invalid → `0x52`;
  checksum/XOR/AA đúng.
- Fault injection: `nack` (0x52), `timeout` (không reply), `disconnect`
  (`OSError`), `bad_checksum`, `bad_echo`, `malformed_length`, `drop_report`,
  `corrupt_read` (payload đổi nhưng checksum hợp lệ — dùng test readback mismatch);
  hỗ trợ `target='write'|'read'`, `after_write`, `skip`.
- Protocol log: list `device.log` (seq/ts/direction/hex/frame fields/note) +
  `log_jsonl(path)`.

---

## 5. Confidence & experimental policy

- Confidence chuẩn hoá từ `parameter-map.json` bằng `normalize_confidence`
  (map trong `meta.confidence_mapping`; bổ sung `meta.phase2_sdk` và
  `sdk_reference` trong JSON cập nhật, backup `parameter-map.json.bak`).
- Mặc định **mọi field read-only**; write cần `experimental=True` +
  `risk_acknowledged=True` cho unverified + `SafetyLayer`.
- `r33 0x32` chỉ qua `allow_experimental_values=True` (Experimental path); allowlist
  cũ `Client.write_r33 {0x00,0x64}` giữ nguyên.
- `G0.mode`/`G0.flags`/`G1.gate` là `verified-static` → chỉ cần `experimental=True`
  ở control object (không cần risk ack); ví dụ `G0Control(experimental=True)`.
- Bank03: chỉ `diagnostic_read_bank03_raw`, không audio control, không write API,
  không nằm trong backup/diff/write mặc định.

---

## 6. Bug fixed & test surface

- `Client.write_r33` trước đây gọi `Frame(0xa1, addr, slot, group, index, record,
  r33_data)` → `ValueError: echo must be exactly two bytes`. Đã sửa thành
  `Frame(0xa1, addr, slot, group, index, record, b'\0\0', payload)`; frame kỳ vọng
  `77 77 77 ee a1 01 00 04 00 21 00 00 08 00 64 00 00 00 00 00 00 00 e9 aa`.
- Thêm `Client.write_record(group, index, record, payload, *, slot=0,
  experimental=False)` (group 4 only, echo `b'\0\0'`, ACK echo/len/XOR/AA/padding
  strict) và `ReadOnlyClient.read_global(index)` cho G0/G1/G2 (`index in 2,5,6`).
- Tests: cũ 20 + mới (`test_client_write`, `test_sdk_metadata`,
  `test_sdk_peq`, `test_sdk_output_routing_crossover`, `test_sdk_time_globals`,
  `test_sdk_preset`, `test_sdk_transport`, `test_mock_dsp`, `test_safety`,
  `test_experiments`) — chạy `cd python-zac009 && python3 -m unittest discover
  tests -v`.

---

## 7. Giới hạn chưa xác minh (không được nâng confidence)

- Đơn vị/nghĩa gain r31/r32/r00..r30, time r31[4:6], Q, r31 polarity/eq_on/
  eq_preset, r34/r35, lane L/R của r33: DCP-static candidate hoặc data-based;
  chưa có firmware peer hay capture DSP cho ZAC.
- Route matrix 8×10 semantics, mixing weight %, polarity semantics (byte1),
  delay ms/cm, clamp HPF≥1000 / strict lpf<hpf / HPF slope 7→6: chưa chứng minh
  cho ZAC; SDK không áp clamp DCP trừ khi software sanity range (freq 1..20000,
  type 0..2, HPF slope 0..6, LPF slope 0..7) hoặc caller gọi helper sanitize
  tường minh.
- r34/r35 DCP labels/semantics (Threshold/Ratio/At.Time/Re.Time, Level/At.Time,
  Level dBu, At.Time ms) chỉ là candidate trên DCP680; Re.Time formatter
  `0x4b4bc0` còn mâu thuẫn; ZAC values mismatch DCP defaults.
- Source control id 2063 (no-op, no storage), NoiseGate block0 +0x108 only,
  no ms→raw parser, no Wine/preset sample/dynamic differential.
- EEPROM layout/persist, active slot/name side effects, async flush timing: chưa
  đo; chỉ mô phỏng.
- Bank03 layout/labels: `unverified-data`; chỉ diagnostic read.
- Chưa có bất kỳ kết quả live/dynamic nào; mọi dry-run trong test là
  `SIMULATION`.
