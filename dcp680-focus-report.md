# DCP680 / ZAC-009 — báo cáo tổng hợp 8 mục (offline)

Thời điểm: 2026-12-23. Ràng buộc: không gửi lệnh tới thiết bị thật, không flash,
không factory reset, không kết nối USB/UART/COM thật. Mọi kết quả dưới đây là đọc file
local / decompile tĩnh / test trên PTY nội bộ.

## 0. Bảng index deliverable

| Mục | Deliverable | Trạng thái |
|---:|---|---|
| 1 | `baud-usart2-audit.md`; sửa `startup-clock-dsp.md`, `usart2-decoder/README.md`, `u2dec.py`; `baud_calc.py` (`--check` PASS), `baud_audit.py/.out` | **XONG** verified-static |
| 2 | `dcp680-gui-handlers.md`; decompile `dcp_108_ddx.txt`, `dcp_108_handlers.txt`, `dcp_stub108.out`, `dcp_stub108.out`; scripts `dcp_msgmap_scan.py`, `dcp_pfn_list.py`, `dcp_stub_scan.py`, `dcp_map108_groups.py` | **PARTIAL**: dialog 108 đầy đủ; handler cho các control khác không tìm thấy (ghi rõ trong file) |
| 3 | `dcp680-296-buffer-map.md`; `dcp_bank_fields.py`, `dcp_296fields_writers.txt`, `dcp_bank296.txt` | **XONG cho phần chứng minh được**; r09–r30/r33/r34/r35 semantics còn unverified |
| 4 | `dcp680-preset-differential.md`; `dcp_preset_diff.py` (`--selftest` PASS) | **KHÔNG THỰC HIỆN ĐƯỢC động** (không có preset sample, không có wine); không bịa |
| 5 | `dcp680-mock/` (`README.md`, `mock_transport.py`, `mock_pty_test.py`, `mock_test.log`) | **XONG**; mock PTY test PASS; transport xác định COM+HID |
| 6 | `dcp680-zac-r31-r35-compare.md` | **XONG** (schema vs semantics tách rõ) |
| 7 | `i2c-audit-report.md`; `i2caudit_decode.py`, `i2caudit_decode_all.py`, `i2caudit_segments.json`, `i2caudit_i2c-sr-extract.json`; sửa `i2c-analysis/parse_i2c.py` | **XONG** — kết luận 15 byte là capture artifact; cần recapture |
| 8 | `parameter-map.json` (updated, validated), `parameter-map.md` (§9), `dcp_update_param_map.py` | **XONG** |

## 1. Baud USART2 — kết quả chính

- USART2 = APB1 (`PCLK1 = 36 MHz`), không phải APB2; `FUN_08009DA0` chỉ dùng PCLK2 (72 MHz)
  cho base USART1 `0x40013800`.
- Firmware ghi BRR: USART1 `0x04E2` (57600), **USART2 `0x0271` (57600)**, USART3 `0x0271`
  (57600). `0x04E2` mà ghi vào USART2 ở 36 MHz mới cho 28800.
- Báo cáo cũ ở `startup-clock-dsp.md` đã sửa; decoder giữ default 57600.
- Confidence: **verified-static** (code + hằng số flash); chưa có capture USART2 thực.

## 2. GUI handlers

- DCP680 = PE32 MFC tĩnh ANSI, debug build; transport COM (`CreateFileA`+comm API) +
  USB HID (`SetupDi*`/`HidD_*`); dialog Link 144: 1888=COM,1799=WIFI,1798=USB.
- Dialog 108 (`CH1..CH8 Limiter &&Compression`) message map `0x7BE970` 127 entry → nhóm
  handler theo bảng trong `dcp680-gui-handlers.md` (channel idx 0..7; shared
  `FUN_0043a500/0043a910/0043ac80/…`). Nhãn template: Level / Ratio / At.Time / Re.Time,
  Source, NoiseGate.
- **Không tìm thấy** message map tĩnh cho dialog 136/382/522; do đó handler của
  Delay/POL/Mute/Gain/EQ Q/HPF-LPF/filter type/slope/Threshold/Attack/Release **chưa
  trace được tới field**; chỉ chứng minh được:
  - Gain: `FUN_004b4510` (obj+0x1e62 → `raw*0.1−60 dB`), save `FUN_004b38e0` → r31+2.
  - Time/Delay candidate: `FUN_004b4830` (obj+0x1e68 → ms encoding) → r31+4.
  - Filter: getters `0x4794b0`/`0x478610`/`0x478650` → r32 (freq/type/slope), enum
    Linkwitz-Riley/Bessel/Butterworth; slope 7→6 (formatter 12..48 dB/Oct hoặc 6/12
    dB/Oct tùy mode; enum r32 chưa xác định).
- Ghi rõ giới hạn này trong `dcp680-gui-handlers.md` §4.

## 3. Buffer 296 byte

- Bank `0x81D9E8`, 8 block × `0x128`; r00–r08 = 9 PEQ (8B: u16 freq 1000, u16 gain 600
  = 0 dB display ×0.1−60, u16 Q 0, 2 pad); r09–r30 không có writer (zero).
- r31 `+0xF8`: `[1,0, u16 gain, u16 time, 1,0]` (default; gain/time proven encoding).
- r32 `+0x100`: `[u16 HPF freq≥1000, u8 type 0..2, u8 slope 0..6][u16 LPF freq 20000 if
  ≤HPF, u8 type, u8 slope]`; slope/type đã sửa nhận định cũ "oct,type".
- r33 `+0x108`: zero, không writer.
- r34 `+0x110`: 4×u16 default `[300,56,100,1]` (obj 0x1e76..), semantics unverified.
- r35 `+0x118`: u16×3 `[420,56,100]` + 2B zero, semantics unverified.
- r36 `+0x120`: `char[8]` tên (text control).
- Save chain `FUN_004ada40`; record gửi `0x43fc80(4,ch,rec)` với rec 31/32/34/35.

## 4. Preset differential

- Có string preset/thông báo lỗi (`DCP6800_ALLFile_2.0`, `DCP68C`, `DCP68AC`, `DCP68MAP`,
  `Save Machine Preset`...) ⇒ app có Save/Load preset file.
- **Không có** preset sample offline; **không có wine** ⇒ **không thực hiện** dynamic
  differential. `dcp_preset_diff.py` sẵn sàng (`--selftest` PASS), không có số liệu giả.

## 5. Mock transport

- `dcp680-mock/mock_transport.py`: PTY; mode `zac-dsp` trả `7F 7F 7F … 5A` cho frame
  `5A 5A 5A EE ... AA`; mode `dcp680-com` log frame `68 68 68 EE ... AA` (reply canned
  hoặc generic unverified).
- `mock_pty_test.py` PASS: gửi 24B request, nhận 20B reply đúng `7f7f7f … 5a`; log
  `mock_test.log`. Không mở `/dev/ttyS*`, không USB.

## 6. Đối chiếu ZAC r31–r35

- 296B (DCP) ↔ ZAC Bank04: schema trùng r31 (byte0–5), r32, r34 (4×u16), r35
  (3×u16+2B), r36 name; chỉ **name string** là semantic match. DCP chứng minh thêm gain
  scaling và r32 type/slope; ZAC chưa chứng minh các nghĩa đó.
- 288B (DCP) ↔ ZAC Bank03: chỉ r35 name trùng schema; r31/r34 layout khác.
- DCP 296B chỉ dùng 9 EQ band, ZAC Bank04 31 band → khác biệt lớn.

## 7. Audit I²C 15 vs 24

- Decode raw độc lập xác nhận 15 byte data + STOP tại sample 1766941–1767311 (đúng như
  kết quả cũ), nhưng capture chỉ **1 MHz** trong khi SCL ~2.7–3 sample/bit (~350 kHz)
  ⇒ undersampled; có STOP/NACK giả; CSV sigrok cũng misdecode (Stop sau từng byte).
- Firmware `08006BC4` yêu cầu **24 byte** (`FUN_08006a10(0x390,buf,0x18)`), factory ghi
  24 byte. Kết luận: 15 byte là **artifact capture/decode**, không phải parser drop byte
  và chưa chứng minh firmware đọc 15; cần recapture ≥8–10 MHz.
- Parser cũ `i2c-analysis/parse_i2c.py` có bug inline-annotation/repeated-start; đã sửa
  và thêm raw decoder `i2caudit_decode.py`.

## 8. parameter-map cập nhật

- `parameter-map.json`: thêm `audit_sources`, `confidence_levels` chuẩn hoá
  (`verified-static`, `verified-dynamic-offline`, `unverified-data`, `unverified-peer`),
  `evidence` cho Bank04/Bank03 records, `dcp680_audit` block; JSON validated; backup
  `parameter-map.json.bak-20261223`.
- `parameter-map.md`: thêm §9 tóm tắt; lưu ý không có `verified-dynamic-offline` nào.

## 9. Không có (tránh hiểu nhầm)

- Không có kết quả differential preset thực.
- Không có capture USART2 thực.
- Không chứng minh được handler GUI cho Delay/POL/Mute/EQ Q/HPF-LPF/type/slope/
  Threshold/Attack/Release (chỉ có data-path/format/getter tương ứng).
- Không chứng minh ngữ nghĩa ZAC r34/r35, không xác nhận ZAC r32 byte2/3 = type/slope.
