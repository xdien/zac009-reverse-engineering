# ZAC-009 (MLPH-EV1.03) — Parameter map cho GUI

Tổng hợp từ các báo cáo trước + đợt phân tích này. Bản máy đọc: `parameter-map.json`.
Chỉ phân tích tĩnh/offline; không gửi/ghi thiết bị.

Tin cậy:
* **verified** — thấy trực tiếp trong instruction/byte của firmware.
* **unverified-data** — suy từ giá trị preset/export/ảnh hưởng quan sát được.
* **unverified-peer** — cần firmware/capture phía DSP mới xác nhận.

---

## 1. Bảng tổng hợp nhanh

| Nhóm | Nơi lưu | Kích thước | Đường đọc | Đường ghi | Tin cậy |
|---|---|---:|---|---|---|
| **G0.mode** | RAM `0x200019D8`, EEPROM `0x390` | 1 B | A2 `0x02`; USB A2/09/02; USART2 g9 r0 | A1 `0x02/0x09/0x0A`; USB A1/09/02; key local; main loop PB8 | verified |
| **G0.flags** | `0x200019DA` (`+2`) | 1 B | USB A2/09/02; g9 r0 | restore bit0; USART2 IRQ bit1 (status&0x30) | verified |
| **G0.field3** | `0x200019DB` (`+3`) | 1 B | A2 `0x23`; A2/09/02; g9 r0 | A1 `0x23`; A1/09/02 | unverified-data |
| **G0.1,4..7** | `+1`, `+4..7` | 5 B | A2/09/02; g9 r0 | A1/09/02 | unverified-data |
| **G1.level** | `0x200019E0`, EEPROM `0x398` | 2 B (u16) | A1 `0x07/0x08` reply; A2 `0x03`; USB A2/09/05; g9 r1 | A1 `0x03/0x07/0x08`; USB A1/09/05 | verified (storage)/unverified-peer (unit) |
| **G1.gate** | `0x200019E6` (`+6`) | 1 B | serializers | restore=1; tạm 0 khi switch/bulk/0x23 | verified |
| **G1.2,3,4,5,7** | `0x200019E2..` | 5 B | USB A2/09/05; g9 r1 | A1/09/05 | unverified-data |
| **G2 (8B)** | `0x200019E8`, EEPROM `0x3A0` | 8 B | USB A2/09/06; g9 r2 | A1/09/06 | unverified-data |
| **blob50** | `0x200019A6`, EEPROM `0x355` | 50 B | USB A2/09/40 | USB A1/09/40 | verified (storage)/unverified-data (nghĩa) |
| **Preset name** | `0x20001936 + slot*16`, EEPROM `0x80+slot*16` | 7 slot × 15 B | A2 `0x01`; USB A2/09/00/01 | A1 `0x01` (copy từ slot); USB A1/09/?? | verified |
| **Bank04 block** | RAM `0x20000DA6 + blk*0x128`, template `0x0800C58E` | 10 block × 296 B | USB A2 group 4; USART2 group 4 | USB A1 group 4; panel chỉ mức r31+2 | verified |
| **Bank04 r00..r30** | block+0..+0xF7 | 31 × 8 B | như trên | như trên | verified layout |
| **Bank04 r31** | block+0xF8 | 8 B | — | panel (chỉ `+0xFA`), USB | verified layout/unverified-peer |
| **Bank04 r32** | block+0x100 | 8 B | — | USB | verified |
| **Bank04 r33** | block+0x108 | 8 B | — | USB | unverified-data |
| **Bank04 r34** | block+0x110 | 8 B | — | USB | unverified-data |
| **Bank04 r35** | block+0x118 | 8 B | — | USB | unverified-data |
| **Bank04 r36** | block+0x120 | 8 B | — | USB | unverified-data |
| **Bank03 block** | RAM `0x20000806 + blk*0x120`, template `0x0800D23E`/`0x0800D11E` | 5 × 288 B | USB A2 group 3 (op 0x77) | USB A1 group 3 | verified; **USART2 group 3 bị tắt** |

Ghi chú EEPROM Bank04: `0x400 + slot*0x1120 + 0x5A0 + blk*0x128 + rec*8` (slot 0 → `0x9A0`).
EEPROM Bank03: `0x400 + slot*0x1120 + blk*0x120` (re).

---

## 2. Global (G0/G1/G2) — field id cho GUI

Xem chi tiết: `globals-g0-g1-g2.md`.

### G0 (`0x200019D8`, EEPROM `0x390`, 8B)

| Field id | Offset | Kiểu | Mặc định | Quan sát | Tin cậy | Ghi chú |
|---|---:|---|---|---|---|---|
| `G0.mode` | 0 | u8 | 4 | 2, 4 | verified | panel ±1 clamp 1..3; A1 0x02 không clamp; PB8 → mode 2 |
| `G0.unknown1` | 1 | u8 | 0 | 0 | unverified-data | |
| `G0.flags` | 2 | u8 bitmap | 1 | 3 | verified | bit0: boot/ready; bit1: DSP status &0x30 |
| `G0.field3` | 3 | u8 | 0 | 0 | unverified-data | A1 `0x23`/A2 `0x23` |
| `G0.reserved` | 4..7 | 4 B | 00.. | 00.. | unverified-data | |

### G1 (`0x200019E0`, EEPROM `0x398`, 8B)

| Field id | Offset | Kiểu | Mặc định | Quan sát | Tin cậy | Ghi chú |
|---|---:|---|---|---|---|---|
| `G1.level` | 0..1 | u16 | 60 | 66 | verified/peer | panel ±1, max 66 (`0x42`); gửi g9 r1 (byte0=0 nếu gate=0) |
| `G1.unknown2` | 2 | u8 | 25 (`0x19`) | 25 | unverified-data | |
| `G1.unknown3_4` | 3..4 | 2 B | 0 | 0 | unverified-data | |
| `G1.unknown5` | 5 | u8 | 50 (`0x32`) | 50 | unverified-data | |
| `G1.gate` | 6 | u8 | 1 | 1 | verified | gate group 9 rec1 |
| `G1.unknown7` | 7 | u8 | 0 | 0 | unverified-data | |

### G2 (`0x200019E8`, EEPROM `0x3A0`, 8B)

| Field id | Offset | Kiểu | Mặc định | Quan sát | Tin cậy |
|---|---:|---|---|---|---|
| `G2.raw` | 0..7 | bytes | `06 0C 0F 12 16 17 00 00` | same | unverified-data |

### Blob 50B (`0x200019A6`, EEPROM `0x355`)

| Field id | Kiểu | Mặc định | Quan sát | Tin cậy |
|---|---|---|---|---|
| `blob50` | 50 B | 00 × 50 | 00 × 50 | verified (storage)/unverified-data |

### Preset names

7 slot × 16 B (dùng 15 ký tự) tại `0x20001936`, EEPROM `0x80 + slot*0x10`; slot hiện tại
`0x2000022F` (u8). **verified**.

---

## 3. Bank04 — per-output, 10 block (H1..H10), 37 record × 8B = 296B

`block` = output index (0..9). Record r = byte offset `r*8`.

| Record | Offset | Field id | Kiểu | Đơn vị/mặc định | Tin cậy | Consumer MCU |
|---|---:|---|---|---|---|---|
| r00..r30 | 0..0xF7 | `eq[i].freq` | u16 | Hz; ISO 20..20000 (template: `20,25,32,40,50,63,…`) | verified | không |
| | | `eq[i].gain` | u16 | 0.1 dB (600 = 0 dB) | verified layout / peer unit | không |
| | | `eq[i].q` | u16 | 52 mặc định (0x34) | verified layout / unverified-data | không |
| | | `eq[i].pad` | 2 B | 0 | verified | không |
| r31 | 0xF8 | `r31.enable` | u8 | On/Off (1=On,0=OFF) DCP candidate | verified-static (DCP) / unverified-peer (ZAC) | không |
|| | `r31.polarity` | u8 | **byte1** POL: 0=Pol+,1=Pol- (DCP candidate; NOT byte6) | verified-static (DCP) / unverified-peer (ZAC) | không |
|| | `r31.level` | u16 | 600 mặc định; panel ÷10/×10 | verified (data) / unverified-peer | **có** — panel sub 0x0B..0x12, 0x04, 0x13..0x22; A2 0x0B..0x12 |
|| | `r31.time` | u16 | time: raw<100→raw*0.1 ms; raw≥100→(raw-100)+10 ms; UI clamp [0,960] | verified-static (DCP formatter) / unverified-peer (ZAC) | không |
|| | `r31.eq_on` | u8 | **byte6** EQ on/off (1=On,0=OFF; NOT polarity) | verified-static (DCP) / unverified-peer (ZAC) | không |
|| | `r31.eq_preset` | u8 | **byte7** EQ preset index (ZAC observed 6; DCP default 0 writable) | verified-static (DCP) / unverified-peer (ZAC) | không |
| r32 | 0x100 | `r32.hpf_freq` | u16 | Hz; 20 | verified-static (DCP) / unverified-peer | không |
|| | `r32.hpf_type` | u8 | enum 0=Link_Ril,1=Bessel,2=Butter_W | verified-static (DCP) / unverified-peer | không |
|| | `r32.hpf_slope` | u8 | 0=6dB/Oct,1=12dB/Oct; DCP sanitize 7→6 (HPF only) | verified-static (DCP) / unverified-peer | không |
|| | `r32.lpf_freq` | u16 | Hz; 20000; DCP strict lpf<hpf→20000 | verified-static (DCP) / unverified-peer | không |
|| | `r32.lpf_type` | u8 | enum 0=Link_Ril,1=Bessel,2=Butter_W | verified-static (DCP) / unverified-peer | không |
|| | `r32.lpf_slope` | u8 | mode-dependent (mode field +0x840 absent ⇒ ZAC label unknown) | verified-static (DCP) / unverified-peer | không |
| r33 | 0x108 | `routing.lane[0..7]` | u8[8] | 0x00/0x64 (100) | unverified-data | không |
| r34 | 0x110 | `r34.id` | u16 | 1..6 / DCP Threshold candidate (default 300) | unverified-data | không |
|| | `r34.c56` | u16 | 56 / DCP Ratio candidate | unverified-data | không |
|| | `r34.c500` | u16 | 500 / DCP At.Time candidate (default 100) | unverified-data | không |
|| | `r34.flag` | u8 | 1 / DCP Re.Time candidate byte (default 1) | unverified-data | không |
|| | `r34.pad` | u8 | 0 / padding | unverified-data | không |
| r35 | 0x118 | `r35.c420` | u16 | 420 (form B: 0) / DCP Level candidate | unverified-data | không |
|| | `r35.c56` | u16 | 56 (form B: 0) / DCP At.Time candidate | unverified-data | không |
|| | `r35.c500` | u16 | 500 (form B: 1) / DCP Re.Time candidate unresolved | unverified-data | không |
|| | `r35.flag` | u8 | 0 / DCP pad | unverified-data | không |
|| | `r35.dd` | u8 | 0/1 (ZAC H8=1; DCP writer leaves 0) | unverified-data | không |
| r36 | 0x120 | `r36.name` | char[8] | 7 space + NUL (template); 00 trong preset | unverified-data | không |

Template Bank04 block0 (verified bytes): r31 `0100580200000006`, r32 `14000001204e0001`,
r33 `6400000000000000`, r34 `01003800f4010100`, r35 `a4013800f4010000`,
r36 `2020202020202000`.

Form B của r35 (mode02 H9/H10): `00 00 01 00 00 00 00 01`.

---

## 4. Bank03 — 5 block × 288 B (36 record), group 3 (USB)

| Record | Offset | Field id | Kiểu | Mặc định | Tin cậy | Consumer |
|---|---:|---|---|---|---|---|
| r00..r30 | 0..0xF7 | `eq[i].*` | 8B | giống Bank04 EQ (freq ISO, gain 600, Q 52) | verified | không |
| r31 | 0xF8 | `b3.r31` | 8B | `00 00 01 01 00 00 C2 01` (block0: level=450) / `…58 02` (block1: 600) | unverified-data | không |
| r32 | 0x100 | `b3.crossover` | 8B | `14 00 00 00 20 4E 00 00` (HPF 20, LPF 20000, type 0) | verified | không |
| r33 | 0x108 | `b3.r33` | 8B | 0 | unverified-data | không |
| r34 | 0x110 | `b3.r34` | 8B | `20 03 38 00 F4 01 00 00` = [800,56,500,0,0] | unverified-data | không |
| r35 | 0x118 | `b3.name` | char[8] | 7 space + NUL | verified (template) | không |

Điều kiện `block == G0[0]` → `080098EC(3,…)` no-op (xem `bank03-condition-g0.md`).
**Bank03 hiện chỉ truy cập được qua USB group 3 (A1 ghi/A2 đọc op 0x77); không gửi DSP.**

---

## 5. Lệnh panel (UART1) — tóm tắt cho GUI

Request: `55 55 55 DD A1|A2 sub p1 p2 p3 xor A5`; Response: `55 55 55 DD len 51|53 … A5`.

| Nhóm | Sub | Ý nghĩa | Ghi field |
|---|---|---|---|
| A1 | `0x01` | chọn preset p1 | preset slot + Bank04 bulk |
| A1 | `0x02` | mode = p1 | `G0.mode` |
| A1 | `0x09` / `0x0A` | mode ∓1 (clamp 1..3) | `G0.mode` |
| A1 | `0x03` | G1.level = p1 | `G1.level` |
| A1 | `0x07` / `0x08` | G1.level ±1 (0..66) | `G1.level` |
| A1 | `0x04` | block4+5 level = p1×10 | `r31.level` (blk 4,5) |
| A1 | `0x0B..0x12` | block 0..7 level = p1×10 | `r31.level` |
| A1 | `0x13..0x22` | block 8..15 level ±1 (BUG: block = sub−0x0B, tới 23) | `r31.level` |
| A1 | `0x23` | G0[3] = p1 | `G0.field3` |
| A2 | `0x01` | đọc tên slot p1 | preset name |
| A2 | `0x02` | đọc mode | `G0.mode` |
| A2 | `0x03` | đọc G1.level (2B) | `G1.level` |
| A2 | `0x04` | đọc block4 level (÷10) | `r31.level` |
| A2 | `0x0B..0x12` | đọc block 0..7 level (÷10) | `r31.level` |
| A2 | `0x23` | đọc G0[3] | `G0.field3` |
| A2 | `0x51` | ping → `05 51 53 07 A5` | — |
| cả hai | khác | lỗi `04 52 56 A5` (A2) / im lặng (A1) | — |

Chi tiết/hằng xor: `usart1-command-map.md`.

---

## 6. USB A1/A2 — đường chỉnh "read-only fields"

Các field không chỉnh được qua panel (EQ, crossover, routing, r34, r35, r36, G2) chỉ
chỉnh được qua USB A1 (group 4 = Bank04, group 3 = Bank03, group 9 = G0/G1/G2 8B).
File `usart1-command-map.md` chỉ mô tả USART1 (panel); USB A1/A2 nằm ở
`verified-run/evidence/decompiled/0800a1a0.c`, `0800802c.c`. **verified**.

---

## 7. Trạng thái "consumer" và việc cần test/capture để nâng tin cậy

| Item | Hiện trạng | Cần gì |
|---|---|---|
| `G1.level`, `r31.level`, `r34/r35` đơn vị | unverified-peer | capture USART2 + tài liệu/firmware DSP |
| `r34/r35` delay/phase/compressor | unverified-data | capture + thay đổi tham số và/hoặc app CHS source-level |
| `r33` routing semantics | unverified-data | quan sát âm thanh/đổi từng lane |
| `G0[1,3,4..7]`, `G1[2..5,7]`, `G2` | unverified-data | thay đổi qua USB A1/09/* và đo DSP |
| EEPROM layout thực | chưa có dump | dump EEPROM `0x390..0x3A7` / `0x9A0+` |
| Bank03 | chức năng USB OK; DSP gửi no-op | xác nhận bằng capture (không có frame group 3) |
| Reset flags | firmware không đọc RCC_CSR | — |

---

## 8. Script/nguồn

`paramap_dump.py`, `paramap_b3dump.py`, `paramap_check.py`; JSON: `parameter-map.json`;
báo cáo liên quan: `usart1-command-map.md`, `globals-g0-g1-g2.md`,
`startup-clock-dsp.md`, `r34-r35-hypotheses.md`, `bank03-condition-g0.md`,
`dsp-schema-compare.md`, `usart2-decoder/README.md`.

---

## 9. Cập nhật 2026-12-23 — audit DCP680 + baud + I²C

- **Confidence chuẩn hoá**: `verified-static`, `verified-dynamic-offline`,
  `unverified-data`, `unverified-peer` (map trong `parameter-map.json.meta`). Không có
  `verified-dynamic-offline` nào được tạo (không chạy app/không có preset sample).
- **USART2**: sửa `startup-clock-dsp.md` — USART2 là APB1 36 MHz, BRR `0x0271`
  (57600), không phải `0x04E2`/APB2. `baud-usart2-audit.md`, `baud_calc.py --check`.
- **Đối chiếu DCP680**: `dcp680-zac-r31-r35-compare.md`
  - schema trùng: Bank04 r31 byte0–5 (`01 00 58 02 00 00`), r32 8B, r34 4×u16, r35
    3×u16+2B, r36 name 8B; Bank03 r35 name.
  - ngữ nghĩa chứng minh: chỉ name string; DCP chứng minh r31+2=Gain (×0.1 dB−60) và
    r32 byte+2=filter type (0..2), byte+3=slope (0..6) — **chưa** chứng minh cho ZAC.
  - DCP680 296B chỉ dùng 9 EQ band (r00–r08), r09–r30 trống; ZAC Bank04 dùng 31 band.
- **Handler DCP680**: dialog 108 message map `0x7BE970` + groups (`dcp680-gui-handlers.md`);
  Delay/POL/Mute/Gain/EQ Q/HPF/LPF/filter type/slope/compressor: data-path/formatting
  verified, GUI event handler cho các control này **chưa tìm thấy** (dialog 136/382/522
  không có message map tĩnh).
- **Preset**: string tên file có, nhưng không có sample/wine → `dcp_preset_diff.py`
  sẵn sàng (`--selftest` PASS), **không có kết quả dynamic**.
- **I²C**: 15 byte tại 0x390 là do capture 1 MHz undersample; firmware yêu cầu 24 byte
  (`08006bc4:117`). Xem `i2c-audit-report.md`; parser cũ đã sửa (`i2c-analysis/parse_i2c.py`),
  decoder raw mới `i2caudit_decode.py`.
- **Mock**: `dcp680-mock/` (PTY mock, `mock_pty_test.py` PASS; không chạm cổng thật).

---

## 10. Appendix — Task5 integration (DCP680 static → SDK/parameter-map)

Nguồn: `dcp680-task5-report.md`; báo cáo tích hợp: `task5-integration-report.md`.
DCP semantics là `verified-static` trên DCP680; ZAC vẫn `unverified-peer`/`unverified-data`.

- **r31:** field id đổi `pad1/flag6/ver7` → `polarity` (byte1), `eq_on` (byte6),
  `eq_preset` (byte7); alias cũ `r31.flag6→r31.eq_on`, `r31.ver7→r31.eq_preset`,
  `r31.pad1→r31.polarity`. Byte1 POL `0=Pol+`, `1=Pol-`; byte6 EQ on/off;
  byte7 preset index (ZAC `6` candidate, DCP default `0` writable). ZAC
  `01 00 58 02 00 00 00 06` (byte6=0,byte7=6) khác DCP defaults
  `01 00 58 02 00 00 01 00` (byte6=1,byte7=0).
- **Time r31[4:6]:** `raw<100 → raw*0.1 ms`; `raw>=100 → (raw-100)+10.0 ms`;
  99→9.9, 100→10.0, 101→11.0, 420→330.0; UI clamp `[0,960]` candidate; setter
  không clamp; không có parser ms→raw.
- **r32:** field id/JSON đổi `hpf_oct→hpf_slope`, `lpf_oct→lpf_slope`; enum DCP
  type `0=Link_Ril/1=Bessel/2=Butter_W`, HPF slope `0=6dB/Oct/1=12dB/Oct`, LPF
  slope mode-dependent (mode field `obj+0x840` không có trong record ⇒ ZAC label
  không xác định). Sanitize `FUN_0043f870`: HPF<1000→1000; `lpf_freq < hpf_freq`
  **strict** →20000; chỉ HPF slope 7→6; không clamp type/LPF slope 7/OFF; SDK
  `dcp_sanitize_candidate()` không auto-apply.
- **r34/r35:** thêm `dcp_semantics_candidate`/`dcp_evidence`/`mismatch`; giữ field
  id cũ (`id`,`c56`,`c500`,`flag`,`pad`; `c420`,`c56`,`c500`,`flag`,`dd`) để
  tương thích SDK. DCP r34 candidate `[Threshold,Ratio,At.Time,Re.Time]`
  defaults `[300,56,100,1]`; r35 `[Level,At.Time,Re.Time]` + pad defaults
  `[420,56,100,0]`; Level 420→12.0 dBu, At.Time 56→50 ms, Re.Time unresolved
  (`0x4b4bc0`). ZAC r34 `[4,56,500,1,0]`, r35 `[420,56,500,0,1]` mismatch ⇒
  **không map ZAC**; giữ unverified-data.
- **Dialog 108 / Source / NoiseGate:** Source id 2063 handler `0x43a420` no-op,
  no storage. NoiseGate 2059/2060 → `0x4d3d60` → InData `+0x1e7c` → 288B bank
  block0 `+0x108` (`r33[0]`) only element 0; propagation unverified.
- **Tests:** `python3 -m unittest discover tests` → 95 PASS (xem
  `task5-integration-report.md`). Test 8 đổi sang `r31[1]` (byte1), gated
  `enabled=false/requires_risk_review=true`; `r31[6]` là EQ on/off không dùng cho polarity.
