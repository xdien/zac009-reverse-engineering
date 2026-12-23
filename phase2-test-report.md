# Phase 2 Test Report — ZAC-009 DSP SDK / Mock / Safety / Experiments

**Ngày:** 2026-12-23 (offline workspace)
**Phạm vi:** chỉ file + mock trong bộ nhớ. **Không mở `/dev/hidraw*`, không
UART/COM, không gửi lệnh tới thiết bị thật, không flash, không factory reset,
không khai thác bug firmware.** Không có kết quả live/dynamic nào được tạo.

---

## 1. Kết quả test thật (command + output)

Command:

```bash
cd python-zac009 && python3 -m unittest discover tests -v
```

Kết quả thật (exit code 0):

```
test_blocked_os_write_faults_transport_without_retry (test_zac009.LinuxTransport.test_blocked_os_write_faults_transport_without_retry) ... ok
test_os_prefix_and_strict_report_using_local_socket (test_zac009.LinuxTransport.test_os_prefix_and_strict_report_using_local_socket) ... ok
test_sysfs_exact_identity_and_ambiguity (test_zac009.LinuxTransport.test_sysfs_exact_identity_and_ambiguity) ... ok

----------------------------------------------------------------------
Ran 92 tests in 0.582s

OK
```

- **Tổng 92 tests PASS**, gồm 20 tests cũ (`test_zac009.py`, `test_inspector.py`)
  vẫn PASS + 72 tests mới.
- File test mới:
  - `python-zac009/tests/test_client_write.py` (4)
  - `python-zac009/tests/test_sdk_metadata.py` (6)
  - `python-zac009/tests/test_sdk_peq.py` (6)
  - `python-zac009/tests/test_sdk_output_routing_crossover.py` (8)
  - `python-zac009/tests/test_sdk_time_globals.py` (7)
  - `python-zac009/tests/test_sdk_preset.py` (5)
  - `python-zac009/tests/test_sdk_transport.py` (4)
  - `python-zac009/tests/test_mock_dsp.py` (13)
  - `python-zac009/tests/test_safety.py` (13)
  - `python-zac009/tests/test_experiments.py` (6)
- Log đầy đủ (nếu cần đối chiếu): `_phase2_unittest.out` trong workspace.

## 2. Bug fix — `Client.write_r33` echo bytes

- Trước: `Frame(0xa1, addr, slot, group, index, record, r33_data)` thiếu echo →
  `ValueError: echo must be exactly two bytes`.
- Đã sửa: `Frame(0xa1, addr, slot, group, index, record, b'\0\0', payload)`.
- Frame kỳ vọng đã kiểm byte-exact trong `test_client_write.py`:
  `77 77 77 ee a1 01 00 04 00 21 00 00 08 00 64 00 00 00 00 00 00 00 e9 aa`.
- Thêm `Client.write_record(group, index, record, payload, *, slot=0,
  experimental=False)` (group 4, record 0..0x24, 8 B, ACK strict: type 0x51,
  echo 7 byte, length 0, terminator AA, XOR, padding zero) và
  `ReadOnlyClient.read_global(index)` (G0/G1/G2 qua `A2/09/02,05,06`).
- Test ACK lỗi (bad XOR/echo/terminator/type 52/type 50/length/padding) đều bị
  reject và session faulted, không retry (4 tests `test_client_write.py` PASS).

## 3. Verification bổ sung

### JSON / parameter-map

```bash
python3 -m json.tool parameter-map.json > /dev/null   # exit 0
```

- Backup trước khi sửa: `parameter-map.json.bak` (27550 B, bản gốc).
- Bản cập nhật: 37098 B, giữ nguyên các key cũ; thêm `meta.phase2_sdk`,
  `confidence_normalized`/`sdk` cho records/globals, `bank03.sdk`,
  `sdk_reference` (baseline hash, field confidence normalized, test names).
- Confidence chuẩn hoá xuất hiện: `verified-static`, `unverified-data`,
  `unverified-peer` (không tạo `verified-dynamic-offline`).

### Mock CLI (offline, không mở thiết bị)

```bash
cd python-zac009
python3 -m zac009_sdk.mock_dsp --json --preset ../preset-mode4/bank-04.bin
```

Output thật (exit 0):

```json
{
  "block7_sha256": "f30966f5e5d9430b8771fd635a894e24b58f59d2541fc679058fbc5705ba13e4",
  "demo": "no write was sent to real hardware",
  "eeprom_pending_after_flush": false,
  "mock": true,
  "r33_readback_hex": "6464646464646464",
  "source": "../preset-mode4/bank-04.bin",
  "version": "MLPH-EV1.03",
  "warning": "In-memory protocol/state simulation only; NOT evidence of DSP audio behavior."
}
```

### Dry-run Experimental Plan trên Mock

`tests/test_experiments.py` validate:
- 8 tests đúng thứ tự, đủ 8 mục bắt buộc, baseline SHA/record SHA khớp file thật
  `preset-mode4/bank-04.bin` (bank SHA `7f615bd0…1a0e`, block7 SHA
  `f30966f5…13e4`).
- Exact byte diff khớp record thật; Test 8 `enabled=false`,
  `requires_risk_review=true`.
- Dry-run 15 bước trên `MockDsp` (Experimental Mode + risk ack +
  `allow_experimental_values=True`) tất cả `status='verified'` trong mô phỏng,
  gắn nhãn `SIMULATION`; **không phải kết quả thí nghiệm DSP**.
- Source scan test xác nhận `zac009_sdk/*.py` không chứa `os.open(`, `os.read(`,
  `/dev/hidraw`, `Hidraw(`, `serial.Serial`, `ttyS`, mở `/dev/...`.

## 4. Deliverables đã ghi

- `python-zac009/zac009_sdk/`: `__init__.py`, `errors.py`, `metadata.py`,
  `peq.py`, `output.py`, `routing.py`, `crossover.py`, `time_alignment.py`,
  `globals.py`, `preset.py`, `transport.py`, `safety.py`, `experiments.py`,
  `mock_dsp.py`, `README.md`.
- `python-zac009/zac009/client.py`: fix `write_r33`; thêm `write_record`,
  `read_global`; giữ 20 test cũ PASS.
- Tests mới: `tests/test_client_write.py`, `tests/test_sdk_metadata.py`,
  `tests/test_sdk_peq.py`, `tests/test_sdk_output_routing_crossover.py`,
  `tests/test_sdk_time_globals.py`, `tests/test_sdk_preset.py`,
  `tests/test_sdk_transport.py`, `tests/test_mock_dsp.py`,
  `tests/test_safety.py`, `tests/test_experiments.py`.
- Docs: `experimental-test-plan.md`, `sdk-architecture.md`,
  `gui-architecture.md`, `phase2-test-report.md`, `parameter-map.json` (+
  `parameter-map.json.bak`).

## 5. Những vấn đề chưa xác minh / giới hạn (không nâng confidence)

1. **Không có thực nghiệm live/dynamic nào.** Toàn bộ test plan chỉ ở trạng thái
   `PREPARATION_ONLY_NOT_EXECUTED`; kết quả mock là mô phỏng protocol/state,
   không phải bằng chứng DSP xử lý âm thanh.
2. **Ngữ nghĩa tham số vẫn unverified**:
   - gain `raw*0.1−60 dB` (DCP formatter hypothesis, chưa live-verify ZAC);
   - time r31[4:6] `raw<100 → *0.1 ms`, `raw≥100 → −90 ms` (DCP hypothesis);
   - Q raw scale, r31 polarity/eq_on/eq_preset candidate (DCP static candidate; byte6 is EQ on/off, byte1 is POL; xem mục 6 Task5);
   - routing lane 0/1/2..7 → L/R parity hypothesis; weight % 50 → −6 dB giả định
     tuyến tính;
   - r32 type enum (`Linkwitz-Riley/Bessel/Butterworth`) và slope dB/oct labels
     chỉ là candidate; clamp HPF≥1000/slope 7→6 của DCP không áp cho ZAC;
   - r34/r35, r36 semantics, G0[1,3,4..7], G1[2,3,4,5,7], G2: `unverified-data`.
3. **EEPROM flush bất đồng bộ**: chỉ mô phỏng `pending_flush`/`flush_eeprom`,
   readback RAM không chứng minh persist; mất nguồn trước flush có thể mất thay
   đổi; chưa live test persistence/rollback persist.
4. **Bank03**: chỉ `diagnostic_read_bank03_raw` read-only, `unverified-data`,
   không audio control, không write API; Safety Layer reject group 3. Không có
   bằng chứng mới về Bank03.
5. **Bug firmware không được thử/khai thác**: MockDsp từ chối block≥10,
   record≥37, N≠8, group 3; không expose block10 path hay UART1 bug.
6. **GUI**: mới có kiến trúc/API contract (`gui-architecture.md`), chưa cài GUI
   hoàn chỉnh.
7. **Timing/USB/EERPOM**: không có capture mới, không có preset differential
   thật (không có sample DCP680/DSP peer); các hạn chế cũ trong
   `parameter-map.json.meta.audit_sources` vẫn giữ nguyên.
8. **Ràng buộc môi trường**: không thêm dependency ngoài Python stdlib; không
   commit/push (để cha verify).

## 6. Task5 integration (DCP680 static follow-up, offline)

- **Thay đổi chính:** `parameter-map.json` (+`.bak-task5`) cập nhật r31 field
  names (`polarity` byte1, `eq_on` byte6, `eq_preset` byte7), r32 `hpf_slope`/
  `lpf_slope` + enum/sanitize, r34/r35 thêm `dcp_semantics_candidate`/
  `dcp_evidence`/`mismatch`; SDK `output.py`/`crossover.py`/`time_alignment.py`/
  `experiments.py`/`metadata.py`/`__init__.py`; docs `parameter-map.md`,
  `experimental-test-plan.md`, `sdk-architecture.md`, `gui-architecture.md`,
  `dcp680-296-buffer-map.md`, `dcp680-zac-r31-r35-compare.md`; báo cáo
  `task5-integration-report.md`. Không sửa `dcp680-task5-report.md`/`t5_*`.
- **Test thật:** `cd python-zac009 && python3 -m unittest discover tests` →
  **95 tests PASS** (92 cũ + 3 test methods mới: r31 Task5 labels/mismatch,
  r32 `dcp_sanitize_candidate` boundaries, parameter-map r31/r32/r34/r35
  consistency; nhiều assertion mới thêm trong test cũ cho time 99/100/101/420/
  960, Test 8 byte1/byte6, sanitize strict `<`/HPF-only 7→6).
- **JSON valid:** `python3 -m json.tool parameter-map.json` exit 0.
- **Open issues còn lại (không nâng confidence ZAC):**
  - Source control dialog 108 id 2063 handler `FUN_0043a420` no-op, không storage.
  - NoiseGate 2059/2060 → InData `+0x1e7c` → 288B bank block0 `+0x108` (`r33[0]`)
    chỉ phần tử 0; propagation sang block khác chưa xác minh.
  - Không có parser ms→raw cho time alignment (chỉ raw-step/UI clamp `[0,960]`).
  - Không có formatter/scale cho r34; Re.Time formatter `0x4b4bc0`
    (`Atk*N`/blank, default 100) mâu thuẫn nhãn Re.Time — unresolved.
  - ZAC r31 byte6/7 mismatch DCP defaults (`0/6` vs `1/0`); r32 LPF slope label
    không xác định (mode `obj+0x840` absent); r34/r35 ZAC values mismatch DCP
    defaults ⇒ schema similarity only, ZAC vẫn unverified-peer/unverified-data.
  - Không có Wine/preset sample ⇒ dynamic differential not performed.
  - Không có reader 296-bank→object trong DCP (output-only likely; "no other
    consumer" medium confidence).
  - Mọi thứ vẫn offline, không chạm `/dev/hidraw*`, USB/UART/COM, không flash/reset.
