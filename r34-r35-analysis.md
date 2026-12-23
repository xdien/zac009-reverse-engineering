# ZAC-009 (MLPH-EV1.03) — Giải mã record r34 (0x110) và r35 (0x118) trong Bank 04

Phạm vi: **chỉ phân tích tĩnh/offline**. Không gửi lệnh USB/UART, không ghi thiết bị, không
factory reset, không flash, không dùng app/UI/mạng. Mọi kết luận dưới đây đọc từ file local.

| Nguồn | Giá trị dùng trong báo cáo |
|---|---|
| `input/flash_64k.bin` | SHA-256 `97a5085c2266c5662e2079731440930fd150f8213fad218578b5ded06b4b2386`; template Bank 04 tại `0x0800C58E + i*0x128`; template Bank 03 tại `0x0800D23E` (block 0) / `0x0800D11E` (block 1..4) |
| `verified-run/evidence/listing.tsv` | SHA-256 `1deaab52a0a4216a66aa8f60d0e21c4063084e680429b2758cc53d6fd53a6819`; mọi địa chỉ VA là VA trong image |
| `verified-run/evidence/decompiled/` + `verified-run/function_map.csv` | đối chiếu listing; **ưu tiên listing khi lệch** |
| `python-zac009/export-01/bank-04.bin` | mode 02, SHA-256 `f11f8713d85faef971c1391476781f3b3a81c2d93cea28926f92a12c0b61ad72` |
| `preset-mode4/bank-04.bin` | mode 04, SHA-256 `7f615bd046db2df4b8924eb261c8304f2520ea84a137afb828f38d9df1571a0e` |
| `backup-20261222-203654/manifest.json` | mode 02; 10/10 block giống hệt `export-01` từng byte (đã kiểm lại 10/10 bằng `r35_dump.py`) |
| `python-zac009/export-01/bank-03.bin` | mode 02, SHA-256 `52dbd4365b026555e3382c056240376d3aa319c7e46c1aa7c38caa4883570517`; 5 block × 288 byte, runtime toàn 0 (chỉ dùng làm ngữ cảnh) |
| `r31-analysis.md`, `r32-analysis.md`, `r00-r30-eq-analysis.md`, `preset-analysis.md` | phương pháp/record layout nền (r33/EEPROM/base…) |

Quy ước độ tin cậy:

- **verified (static)**: thấy trực tiếp trong instruction/byte firmware MCU.
- **unverified (data-based)**: chỉ suy ra từ quan hệ giữa dữ liệu export/template/backup
  (và quan sát âm thanh lịch sử nếu có); không có consumer trong firmware MCU chứng minh.
- **unverified (peer)**: muốn chốt phải có firmware/khai thác phía DSP peer; không có
  trong `flash_64k.bin`.

Vị trí:

- RAM: `B(i) = 0x20000DA6 + i*0x128`, `i=0..9` (H1..H10); record `r` tại `B(i) + r*8`.
  `r34` = record `0x22` = `B(i)+0x110..0x117`; `r35` = record `0x23` = `B(i)+0x118..0x11F`.
- EEPROM slot `s`: `0x400 + s*0x1120 + 0x5A0 + i*0x128 + r*8`; slot 0: `0x9A0 + i*0x128 + r*8`.
- Template Bank 04: `0x0800C58E + i*0x128 + r*8` (bảng con trỏ `0x08008454..0x08008478` và
  `0x0800799C..0x080079C0`, đều trỏ `0x0800C58E + i*0x128`).

---

## 0. Kết luận ngắn

1. **r34 và r35 là 2 record 8 byte opaque, pass-through hoàn toàn ở firmware MCU.**
   Không có bất kỳ instruction nào đọc/ghi/so sánh/clamp/scale/lookup field nào trong
   `0x110..0x11F`, kể cả với displacement động. MCU chỉ copy raw 8 byte (USB A1 A2,
   EEPROM, template) và gửi raw 8 byte qua USART2 cho peer DSP. **verified (static)**.
2. **Panel UART1 không có subcommand nào cho r34/r35/delay/phase.** Quét đủ 36 mục TBB
   A1 `0800B1CC` (sub `0x00..0x23`) và A2 `0800AE0A` (TBB 8 mục + các nhánh so sánh
   `0x0E..0x12, 0x23, 0x51`): mọi sub chỉ chạm `G0/G1`, chọn preset, mode, và `r31+2`
   (`+0xFA`). Không sub nào đọc/ghi `0x110..0x11F`. **verified (static)**.
3. **Không có hằng số/chuỗi nào của r34/r35 trong code**: `0x1A4` không xuất hiện dưới
   dạng immediate; `0x38`, `0x1F4`, `0x500` có trong code nhưng đều là hằng số khác
   (tham số thời gian/khởi tạo, bộ đếm 500 tick, mask RCC, độ dài bộ đệm, …); `420/56/500/800` chỉ tồn
   tại trong *dữ liệu template*. Không có chuỗi `delay/distance/phase`; không có
   `48000 (0xBB80)`, `343 (0x157)`, `344`, `340` trong code. **verified (static)**.
4. **Field layout nhìn từ dữ liệu (physical bytes: verified static; ngữ nghĩa:
   unverified data-based/peer):**
   - `r34 = [u16 id][u16 56][u16 500][u8 1][u8 0]`.
   - `r35` dạng A = `[u16 420][u16 56][u16 500][u8 0][u8 dd]` (`dd` ∈ {0,1});
     dạng B = `[u16 0][u16 1][u16 0][u8 0][u8 1]` (`00 00 01 00 00 00 00 01`).
   - `56` (`0x0038`) và `500` (`0x01F4`) **không đổi** trong mọi block, mọi nguồn
     (30 mẫu Bank 04 + 10 template) và cả template Bank 03 (record cùng vị trí 0x110)
     → chúng là hằng số/khung record, **không phải giá trị tinh chỉnh theo kênh**.
   - `420` (`0x01A4`) cũng không đổi trong mọi block dạng A (mode02, mode04, template).
   - Vì vậy riêng dữ liệu KHÔNG đủ gọi 420/56/500 là "delay per channel đã cân chỉnh".
5. **Ứng viên delay/time-alignment**: chỉ có bằng chứng số học (unverified):
   - Nếu là mẫu @48 kHz, c=343 m/s: `56 → 1.1667 ms → 0.400 m`, `420 → 8.75 ms → 3.001 m`
     (rất tròn!), `500 → 10.4167 ms → 3.573 m` (không tròn), `800 → 16.667 ms → 5.717 m`.
   - Các ứng viên khác: cm (0.56 / 4.20 / 5.00 / 8.00 m), 0.1 ms (5.6 / 42.0 / 50.0 /
     80.0 ms), mm, µs… Không có công thức/đơn vị nào trong MCU.
   - Chốt: **unverified (data-based/peer)**; không đủ bằng chứng để gọi tên "time alignment",
     "phase", "preset" hay "speaker id" cho bất kỳ byte nào.
6. **`id` 1..6**: là `u16 LE` tại `r34+0`; không phải id kênh duy nhất (lặp `1,2,3,4,1,2,3,4`),
   không phụ thuộc mode (mode02 = mode04 10/10 block), khác giữa template và preset.
   Ứng viên: enum kiểu/loại loa–kênh (1..6) hoặc mã nhóm; **unverified (data-based/peer)**.
7. **`dd` (r35 byte 7)**: không phải mute/enable của output (mode04 `dd=1` có cả block nghe
   được H1,H2,H5,H6,H7 lẫn block im H3,H4,H10; mode02 `dd=0` có cả H3 nghe được).
   `dd` co-varies theo preset/mode (mode02: 0 mọi block dạng A; mode04: 1 mọi block trừ H9;
   template: 0). **unverified (data-based/peer)**.
8. **Dạng B** chỉ xuất hiện ở mode02 H9,H10 — đúng 2 kênh có crossover sub (`r32` LPF=100 Hz).
   Dạng B KHÔNG phải "dạng A với dd=1": nó đổi cả 420→0, 56→1, 500→0, dd→1.
   Ứng viên: trạng thái record "chưa đặt/zero + cờ" riêng cho 2 kênh sub mode02;
   **unverified (data-based/peer)**.
9. **Dữ liệu bổ sung tìm được trong flash**: Bank 03 template (288 byte/block = 36 record,
   2 mẫu tại `0x0800D23E` / `0x0800D11E`) có record ở cùng offset `0x110` là
   `20 03 38 00 f4 01 00 00` (`u16 800, 56, 500, 0, 0`) và record cuối `0x118` là
   7 dấu cách + NUL (`20 20 20 20 20 20 20 00`, giống record `r36` = `0x120` của Bank 04
   template). Chỉ là ngữ cảnh: bank 03 layout khác bank 04 (đã cảnh báo trong
   `r31-analysis.md`/`r32-analysis.md`), không dùng để suy ngược layout Bank 04.

---

## 1. Bảng field layout

### 1.1 r34 — record 34 (`0x22`), offset `0x110..0x117`, 8 byte

| Offset | Size | Kiểu | Giá trị quan sát (30 mẫu Bank04 + template; kèm Bank03 tpl) | Ý nghĩa đề xuất | Đơn vị | Range / clamp | Evidence firmware (VA) | Tin cậy |
|---|---:|---|---|---|---|---|---|---|
| `+0..+1` | 2 | `u16 LE` | mode02 & mode04: `1,2,3,4,1,2,3,4,6,5` (theo H1..H10); template: `1,2,3,4,5,6,1,2,3,4`; Bank03 tpl (`+0x110`): `0x0320` = 800 | **id/type enum** (đề xuất: loại/nhóm loa-kênh; chưa xác minh). Không duy nhất, không đổi theo mode | — | Không clamp/validate ở MCU; quan sát Bank04 = 1..6 | Không có consumer; chỉ generic copy `0800A3F4–0800A410`, serialize `08009986–0800999A`, EEPROM `080073F8` | Physical bytes: **verified (static)**; ngữ nghĩa: **unverified (data-based/peer)** |
| `+2..+3` | 2 | `u16 LE` | Luôn `0x0038` = **56** (mọi block, mọi nguồn, cả Bank03 tpl) | Hằng số/khung record (ứng viên bound/param, chưa rõ) | — | Hằng số | Như trên (không access riêng) | **verified (static)** là hằng 56; ngữ nghĩa **unverified** |
| `+4..+5` | 2 | `u16 LE` | Luôn `0x01F4` = **500** (mọi block, mọi nguồn, cả Bank03 tpl) | Hằng số/khung record (ứng viên bound/param, chưa rõ) | — | Hằng số | Như trên | **verified (static)** là hằng 500; ngữ nghĩa **unverified** |
| `+6` | 1 | `u8` | Bank04 (30 mẫu): luôn `0x01`; Bank03 tpl `+0x110`: `0x00` | Cờ/enum (ứng viên enable/present); khác giữa 2 bank | — | 0/1 | Như trên | **verified (static)** giá trị; ngữ nghĩa **unverified** |
| `+7` | 1 | `u8` | Luôn `0x00` (mọi mẫu, cả Bank03 tpl) | Chưa rõ / đệm | — | 0 | Như trên | **verified (static)** luôn 0; ngữ nghĩa **unverified** |

### 1.2 r35 — record 35 (`0x23`), offset `0x118..0x11F`, 8 byte

Có 2 dạng dữ liệu:

- **Dạng A**: `a4 01 38 00 f4 01 00 dd` → `[u16 420][u16 56][u16 500][u8 0][u8 dd]`
- **Dạng B**: `00 00 01 00 00 00 00 01` → `[u16 0][u16 1][u16 0][u8 0][u8 1]`

| Offset | Size | Kiểu | Giá trị quan sát | Ý nghĩa đề xuất | Đơn vị | Range / clamp | Evidence firmware (VA) | Tin cậy |
|---|---:|---|---|---|---|---|---|---|
| `+0..+1` | 2 | `u16 LE` | Dạng A: `0x01A4` = **420** (mọi block, mọi nguồn, kể cả template); Dạng B: `0x0000` | Ứng viên **giá trị** (delay/time-alignment?): hằng 420 ở mọi block dạng A, không đổi theo kênh/nguồn | Ứng viên samples@48k / cm / 0.1 ms (chưa chốt) | Không clamp; chỉ thấy 0, 420 | Không consumer; chỉ generic copy/serialize/EEPROM | Physical bytes **verified (static)**; đơn vị/ngữ nghĩa **unverified (data-based/peer)** |
| `+2..+3` | 2 | `u16 LE` | Dạng A: `0x0038` = **56**; Dạng B: `0x0001` = **1** | Ứng viên bound/param (dạng A) / mã khác ở dạng B | — | Không clamp | Như trên | **verified (static)** giá trị; ngữ nghĩa **unverified** |
| `+4..+5` | 2 | `u16 LE` | Dạng A: `0x01F4` = **500**; Dạng B: `0x0000` | Ứng viên bound/param | — | Không clamp | Như trên | như trên |
| `+6` | 1 | `u8` | Luôn `0x00` (mọi mẫu) | Chưa rõ / đệm | — | 0 | Như trên | **verified (static)** luôn 0 |
| `+7` | 1 | `u8` | Dạng A: `dd` ∈ {0,1}; Dạng B: `0x01` | Cờ (đề xuất: delay/phase/flag; chưa chứng minh) | — | 0/1 | Như trên | **verified (static)** giá trị; ngữ nghĩa **unverified (data-based/peer)** |

Ghi chú:

- Cả hai record đọc tự nhiên là `3×u16 LE + 2×u8` (hoặc `4×u16`): r34 = `[u16, u16, u16, u16]`
  với u16 cuối = `0x0001` (`01 00`); r35 dạng A = `[420, 56, 500, 0x0000/0x0100]`;
  dạng B = `[0, 1, 0, 0x0100]`. Cách đọc `u16` hay `u8+u8` cho 2 byte cuối là tương đương về
  dữ liệu; MCU không phân biệt (không đọc).
- `r34[2:6] == r35[2:6]` (`38 00 F4 01`) đúng trong mọi mẫu dạng A (r34 có `+6=1`, r35 `+6=0`).
  Ở dạng B thì khác (`01 00 00 00`).
- Không có trường nào của r34/r35 bị MCU so sánh, cộng/trừ, nhân/chia, clamp, hay tra bảng.

---

## 2. Bảng giá trị 3 nguồn (đọc lại bằng script, khớp 100% bảng trong đề bài)

### 2.1 r34 (hex 8 byte)

| Block | mode 02 (`export-01`) | mode 04 (`preset-mode4`) | Template (`0x0800C58E + i*0x128 + 0x110`) |
|---|---|---|---|
| H1 (i=0) | `01 00 38 00 f4 01 01 00` | `01 00 38 00 f4 01 01 00` | `01 00 38 00 f4 01 01 00` |
| H2 (1) | `02 00 38 00 f4 01 01 00` | `02 00 38 00 f4 01 01 00` | `02 00 38 00 f4 01 01 00` |
| H3 (2) | `03 00 38 00 f4 01 01 00` | `03 00 38 00 f4 01 01 00` | `03 00 38 00 f4 01 01 00` |
| H4 (3) | `04 00 38 00 f4 01 01 00` | `04 00 38 00 f4 01 01 00` | `04 00 38 00 f4 01 01 00` |
| H5 (4) | `01 00 38 00 f4 01 01 00` | `01 00 38 00 f4 01 01 00` | `05 00 38 00 f4 01 01 00` |
| H6 (5) | `02 00 38 00 f4 01 01 00` | `02 00 38 00 f4 01 01 00` | `06 00 38 00 f4 01 01 00` |
| H7 (6) | `03 00 38 00 f4 01 01 00` | `03 00 38 00 f4 01 01 00` | `01 00 38 00 f4 01 01 00` |
| H8 (7) | `04 00 38 00 f4 01 01 00` | `04 00 38 00 f4 01 01 00` | `02 00 38 00 f4 01 01 00` |
| H9 (8) | `06 00 38 00 f4 01 01 00` | `06 00 38 00 f4 01 01 00` | `03 00 38 00 f4 01 01 00` |
| H10 (9) | `05 00 38 00 f4 01 01 00` | `05 00 38 00 f4 01 01 00` | `04 00 38 00 f4 01 01 00` |

- mode02 == mode04: **10/10 block, cả 8 byte** (verified data).
- 7 byte cuối giống nhau ở **30/30** mẫu Bank04 → `3800f4010100`.
- template == mode04 ở H1..H4 (id 1..4); khác H5..H10.

### 2.2 r35 (hex 8 byte)

| Block | mode 02 | mode 04 | Template |
|---|---|---|---|
| H1 (0) | `a4 01 38 00 f4 01 00 00` (A, dd=0) | `a4 01 38 00 f4 01 00 01` (A, dd=1) | `a4 01 38 00 f4 01 00 00` (A, dd=0) |
| H2 (1) | A, dd=0 | A, dd=1 | A, dd=0 |
| H3 (2) | A, dd=0 | A, dd=1 | A, dd=0 |
| H4 (3) | A, dd=0 | A, dd=1 | A, dd=0 |
| H5 (4) | A, dd=0 | A, dd=1 | A, dd=0 |
| H6 (5) | A, dd=0 | A, dd=1 | A, dd=0 |
| H7 (6) | A, dd=0 | A, dd=1 | A, dd=0 |
| H8 (7) | A, dd=0 | A, dd=1 | A, dd=0 |
| H9 (8) | **B** `00 00 01 00 00 00 00 01` | A, **dd=0** | A, dd=0 |
| H10 (9) | **B** `00 00 01 00 00 00 00 01` | A, dd=1 | A, dd=0 |

Bảng dd theo nguồn (đọc bằng `r35_dump.py`):

| Nguồn | dd (r35 byte 7) theo H1..H10 |
|---|---|
| mode 02 | `0,0,0,0,0,0,0,0,1,1` (H9,H10 = dạng B) |
| mode 04 | `1,1,1,1,1,1,1,1,0,1` |
| template | `0,0,0,0,0,0,0,0,0,0` |

### 2.3 Ngữ cảnh Bank 03 template (không cùng layout Bank 04; chỉ tham khảo)

Handler A2 group 03 dùng 2 con trỏ template `0x0800D23E` (block 0) / `0x0800D11E`
(block 1..4) (`0x0800843C/0x08008440`), stride `0x120` = 288 byte = 36 record (r00..r35);
`selector 0x77` trả 288 byte (`r10=0x120` tại `08008088`). Nội dung:

| Record (offset) | Block 0 `0x0800D23E` | Block 1..4 `0x0800D11E` |
|---|---|---|
| r00..r30 (`0x000..0x0F7`) | 31 band EQ: `(20,600,52)` ISO… giống template Bank04 | y hệt |
| r31 (`0x0F8`) | `00 00 01 01 00 00 c2 01` (u16 cuối = `0x01C2` = 450) | `00 00 01 01 00 00 58 02` (u16 cuối = 600) |
| r32 (`0x100`) | `14 00 00 00 20 4e 00 00` (`20, 0, 20000, 0`) | y hệt |
| r33 (`0x108`) | `00×8` | y hệt |
| r34 (`0x110`) | `20 03 38 00 f4 01 00 00` = **`800, 56, 500, 0, 0`** | y hệt |
| r35 (`0x118`) | `20 20 20 20 20 20 20 00` (7 dấu cách + NUL) | y hệt |

- Hai block Bank03 template **chỉ khác nhau 2 byte** `0xFE/0xFF` (record 31 `+6/+7`: 450 vs 600
  → `0x01C2` vs `0x0258`), mọi byte khác giống nhau.
- Record cuối Bank03 (`0x118`, tức record index 35 = `0x23`) là chuỗi đệm dấu cách, dạng
  "text name 7 ký tự + NUL" — cùng kiểu với `r36` (`0x120`) của Bank04 template
  (`20 20 20 20 20 20 20 00`, runtime `0000000000000000`). **unverified (data-based)** là
  "tên kênh/preset"; chưa có consumer text nào trong MCU.
- Hệ quả cho r34/r35: cặp hằng `56`/`500` lặp lại cả ở template Bank 03 (record 0x110 =
  `[800, 56, 500, 0, 0]`), nên nó là hằng số thuộc *khung record* của template nhà máy,
  không phải giá trị đo/chỉnh. Cảnh báo: bank03 layout khác bank04 (r31 khác, r32 khác) —
  không áp layout bank04 sang bank03.

---

## 3. Trả lời trực tiếp

### 3.1 `id` của r34 (1..6) là gì?

Dữ liệu (verified static ở mức byte; quan hệ: data-based):

- Là `u16 LE` tại `r34+0`; chỉ byte thấp khác 0 (giá trị 1..6 ở Bank04; `0x0320`=800 ở Bank03 tpl).
- **Không duy nhất theo kênh**: `1,2,3,4` lặp lại cho H1..H4 và H5..H8 ở cả 2 mode.
- **Không phụ thuộc mode**: mode02 == mode04 10/10 block (`r34` giống hệt 8 byte).
- **Không phải hằng template**: template `1,2,3,4,5,6,1,2,3,4` khác preset `1,2,3,4,1,2,3,4,6,5`.
- **Không phải padding**: có giá trị biến thiên có cấu trúc; là tham số preset do app/nguồn
  ngoài ghi vào (đường A1 04 overwrite raw 8 byte).

Các khả năng (đều **unverified (data-based/peer)**, không có consumer trong MCU):

| Ứng viên | Ủng hộ | Phản bác |
|---|---|---|
| Mã kiểu/loại loa–kênh (1..6, ví dụ 6 profile loa) | Nhỏ, lặp lại dạng enum; H9/H10 mode02 có id 6/5 trùng 2 kênh sub (`r32` LPF=100); template cấp phát 1..6 theo thứ tự | Template gán 5,6 cho H5,H6 (r32 full-range 20..20000, r35 dạng A dd=0 giống mọi block) nên 5/6 không bất biến là "sub"; H8 "sub" theo quan sát lại id=4 |
| Mã nhóm/kênh của app ("group/hồ sơ") hoặc id preset con | Giá trị nhỏ; mode02/04 giống nhau (thuộc cấu hình tĩnh) | Không có bằng chứng; không phân biệt được với enum loa |
| Không có ý nghĩa vật lý (chỉ là "tag" do app ghi) | Không consumer MCU; pass-through | Không thể phủ định/khẳng định thêm |

Phân bố theo output (quan sát thuần dữ liệu):

| Output | mode 02 id | mode 04 id | template id |
|---|---|---|---|
| H1 | 1 | 1 | 1 |
| H2 | 2 | 2 | 2 |
| H3 | 3 | 3 | 3 |
| H4 | 4 | 4 | 4 |
| H5 | 1 | 1 | **5** |
| H6 | 2 | 2 | **6** |
| H7 | 3 | 3 | **1** |
| H8 | 4 | 4 | **2** |
| H9 | **6** | **6** | **3** |
| H10 | **5** | **5** | **4** |

Ghi chú liên hệ H8/H9/H10: mode04 H7 vs H8 chỉ khác **đúng 1 byte duy nhất `0x110`**
(r34+0 = `03` vs `04`) (verified data). Nhưng H4 cũng id=4; mode02 H3 id=3 lại phát; template
id 4 nằm ở H10. ⇒ Không thể nói id=4 là "sub" hay id 5/6 là "sub" (unverified; chỉ là
quan hệ tình cờ trong 2 snapshot preset). Tương tự, không có liên hệ static nào giữa id 5/6
và `G2` (`06 0C 0F 12 16 17 00 00`) hay bảng `0x0355` (xem §4.6).

### 3.2 `0x01A4 = 420`, `0x0038 = 56`, `0x01F4 = 500` là gì?

- **Trạng thái static (verified):** không có hằng `0x1A4` trong code; `0x38`/`0x1F4` trong code
  chỉ xuất hiện ở các chỗ không liên quan (bảng ở §4.1); không có consumer/scale/clamp/lookup
  nào cho offset `0x110..0x11F`. Các giá trị 56/500/420 **chỉ tồn tại trong dữ liệu template**
  (`flash_64k.bin` tìm thấy `38 00 f4 01` 22 lần: 20 lần trong 10 template block Bank04
  (r34[2:6] & r35[2:6]) + 2 lần trong 2 template block Bank03 (record 0x110); `a4 01 38 00`
  10 lần — đúng r35[0:4] của 10 block template Bank04; `20 03 38 00` 2 lần — Bank03 tpl).
- **Quan hệ dữ liệu:** `56` và `500` là cặp hằng không đổi ở mọi mẫu quan sát (30 Bank04 +
  10 template + 2 Bank03 tpl) ⇒ trông như **bound/hằng descriptor của khung record** chứ
  không phải giá trị tinh chỉnh. `420` cũng không đổi ở mọi block dạng A.
- **Ứng viên số học (chỉ là arithmetic, unverified):**

| Giả thuyết đơn vị | 56 | 420 | 500 | 800 (Bank03 tpl) |
|---|---|---|---|---|
| mẫu @48 kHz, c=343 m/s | 1.1667 ms → **0.400 m** | 8.7500 ms → **3.001 m** | 10.4167 ms → 3.573 m | 16.667 ms → 5.717 m |
| mẫu @44.1 kHz | 1.27 ms → 0.436 m | 9.52 ms → 3.267 m | 11.34 ms → 3.889 m | 18.14 ms → 6.222 m |
| khoảng cách cm (0.01 m) | 0.56 m | **4.20 m** | **5.00 m** | **8.00 m** |
| thời gian 0.1 ms | 5.6 ms | **42.0 ms** | **50.0 ms** | **80.0 ms** |
| thời gian µs | 0.056 ms → 1.9 cm | 0.42 ms → 14.4 cm | 0.50 ms → 17.2 cm | 0.80 ms → 27.4 cm |

Ghi nhận: chỉ riêng giả thuyết "mẫu @48 kHz" cho 2 số tròn đẹp bất thường (56 ↔ 0.40 m,
420 ↔ 3.00 m: `0.40*48000/343 = 55.98`; `3.00*48000/343 = 419.8`), trong khi 500 không tròn
theo mét. Ngược lại giả thuyết cm/0.1 ms cho 420/500/800 tròn nhưng 56 thì không. Vì
không có consumer/công thức trong firmware và không có firmware peer, **không thể chọn
giả thuyết nào**: kết luận **unverified (data-based)** cho ý nghĩa số học, **unverified (peer)**
cho đơn vị/công thức thật.

Loại trừ: không có bằng chứng cho "phase" (giá trị 0..180/0..360 không khớp 420/500),
"preset id" cho 420 (420 không đổi ở mọi block, không phải chỉ số block), và mọi phép
×10/÷10/×48/÷48/×343 trong MCU (không có instruction nào như vậy gắn với 0x110..0x11F;
xem §4.1–4.4).

### 3.3 `dd` (r35 byte 7) và dạng B

- `dd` là byte 7 của r35, chỉ nhận 0/1. Bảng:

| Trạng thái | dd | Nguồn |
|---|---|---|
| mode02 H1..H8 (dạng A) | 0 | mode02 |
| mode02 H9,H10 (dạng B) | 1 | mode02 |
| mode04 H1..H8,H10 (dạng A) | 1 | mode04 |
| mode04 H9 (dạng A) | 0 | mode04 |
| template H1..H10 (dạng A) | 0 | template |

- **Không phải mute/enable của output** (data-based): mode04 `dd=1` ở cả block nghe được
  (H1,H2,H5,H6,H7 — quan sát lịch sử) và block im (H3,H4,H10); mode02 `dd=0` ở H3 nghe được
  và H1,H2,H4 im. Template `dd=0` mọi block. ⇒ dd không phân biệt phát/im.
- `dd` **co-varies theo preset** (mode02 toàn 0; mode04 toàn 1 trừ H9; template 0).
  Ứng viên: cờ cấu hình theo preset/khối (ví dụ bật/tắt time-alignment, đảo pha, hoặc
  "đã cấu hình") — tất cả **unverified (data-based/peer)**.
- **Dạng B** (`00 00 01 00 00 00 00 01`) chỉ có ở mode02 H9,H10 — đúng 2 kênh có r32
  sub (`HPF 20, LPF 100`), và H9/H10 cũng có `r34 id = 6/5` (hai giá trị cao nhất).
  So với dạng A:
  - `u16 +0`: 420 → 0
  - `u16 +2`: 56 → 1
  - `u16 +4`: 500 → 0
  - byte7: dd → 1
  ⇒ Dạng B **không phải** "dạng A với cờ đổi"; là một trạng thái record khác hoàn toàn
  (mọi field thay đổi). Ứng viên: record "mặc định/zero" kèm mã 1, hoặc "không có giá trị
  delay" cho kênh sub (không có cặp 56/500). **unverified (data-based/peer)**.
- Không có phép biến đổi nào giữa A và B trong firmware.

### 3.4 Liên hệ H8/H9/H10 và G0/G1/G2 (0x355)

- H7 vs H8 (mode04): khác **duy nhất byte `0x110`** (`03` vs `04`) — `r34+0`. Mọi byte khác
  (r00..r35, r36) giống hệt. Nếu H8 là "sub" (quan sát lịch sử) thì byte duy nhất mang thông
  tin khác biệt là `r34+0`; nhưng quan hệ "id=4 ⇔ sub" không bất biến (§3.1) →
  **unverified (data-based/peer)**.
- H9: block ngoại lệ ở mọi mode: mode02 dạng B + id 6; mode04 `dd=0` + id 6 + r32
  `(20,768,20000,768)` + r00–r30 khác toàn bộ; mode04 r33 all-lane. Correlation rất mạnh
  nhưng không có consumer MCU để chứng minh nhân quả.
- H10: mode02 dạng B + id 5 + r32 `(20,256,100,256)`; mode04 A dd=1 + id 5 + r32 giống H8.
- **G0/G1/G2 (EEPROM `0x0390/0x0398/0x03A0`) và bảng 50 byte `0x0355` (RAM `0x200019A6`)**:
  là các global/EEPROM riêng. Không có instruction nào đọc G0/G1/G2 hoặc 0x200019A6 để ghi/
  tính `0x110..0x11F`; ngược lại không có đường nào từ r34/r35 ra G0/G1/G2 (không có
  refs chéo trong listing; `0x200019D8/E0/E8` không được pass vào copy loop của A1 group 04,
  và handler A1 09 40 chỉ copy 50 byte vào `0x200019A6` rồi gọi `080098EC(4, r4, 0x1F)` cho
  r31 block 0..5, không chạm record 0x22/0x23). ⇒ **verified (static): không có liên hệ**
  giữa `r34 id 5/6` và G2/`0x355`.

---

## 4. Phân tích tĩnh firmware MCU

### 4.1 Quét fixed-offset / hằng số / chuỗi (kết quả và false-positive đã loại)

Script: `r34_scan.py`, `r34_refs.py`, `r34_constants.py`, `r34_strings2.py`, `r34_patterns.py`,
`r34_templates.py`.

1. **Displacement/absolute `0x110..0x11F`: KHÔNG có.** Không có instruction nào dùng
   displacement `#0x110..#0x11F` (mọi block), cũng không có displacement
   `0x110+i*0x128` (0x110, 0x238, 0x360, 0x488, 0x5B0, 0x6D8, 0x800, 0x928, 0xA50, 0xB78)
   được dùng như địa chỉ dữ liệu.
   - 7 hit "trùng số" đã kiểm và loại:
     | VA | Instruction | Thực chất |
     |---|---|---|
     | `080014B8` | `mov.w r9,#0x800` | tham số 0x800 khi gọi `0800132E` (cấu hình ngoại vi/clock), không phải offset record |
     | `08006F4C` | `ldr.w r3,[r3,#0x800]` | đọc bảng flash `0x08004800` (không phải RAM/Bank04) |
     | `08007144` | `cmp.w r0,#0x800` | so mã phím (phím local), không phải offset |
     | `0800745A` | `mov.w r11,#0x800` | **bit mask dirty block 6** (`0x20<<6`) trong `080073F8` (cùng lane `r9=0x100`, `r10=0x200`, `r8=0x1008`), không phải offset r34 |
     | `08002EB4` | `mov.w r8,#0x118` | tham số độ dài (PMA/USB), không phải offset record |
     | `0800A006`, `0800A072` | `mov.w r1,#0x118` | độ dài buffer USB (`FUN_0800A174(...,0x118,0x40)`), không phải offset record |
2. **Absolute refs trong vùng Bank04 (`0x20000DA6..0x20001935`)** (cột references của
   listing): chỉ có **block base (r00 của block 0..9)** và **r31+2** (`0x20000EA0`,
   `0x20001340`, `0x20001468`). **Không có ref nào tới `0x110..0x11F`**.
3. **Hằng số:**
   - `0x1A4` (420): **0 hit** trong toàn bộ listing.
   - `0x1F4` (500): 2 hit, không liên quan — `08008834 mov.w r8,#0x1f4` (tham số vòng chờ
     trong `080087FC` `app_at_command_workflow`), `0800C230 mov.w r5,#0x1f4` (ngưỡng 500
     tick debounce PB8 trong main loop `0800C1EC`).
   - `0x38` (56): các hit đều là `[sp,#0x38]` / `add r0,sp,#0x38` (offset stack), chuỗi
     `movs r0,#0x38` tại `08001696..080016BA` (tham số thời gian của `08001DC0(0x38)`/
     `08000E5E(0x14)` trong một init sequence, gọi từ `0800212E`), và
     `0800A4E8 cmp r6,#0x38` (so record 0x38 trong nhánh **group 09**, không phải Bank04).
   - `0x500`: mask chờ bit RCC/CDC (`08001FFA`, `08008C26`) và tham số khởi tạo/delay
     (`08002092`, `08003C00`, `08008CC8` gọi `080017B4`/`08007A30`).
   - Không có `0xBB80` (48000), `0x157` (343), `0x158` (344), `0x154` (340) trong code.
4. **Chuỗi ASCII**: chỉ có `"DSP Audio"` (`08008015`, chuỗi version), `"Custom"`
   (`0800D41E`), `"Car Audio"` (`0800D437`), `"DSP Processer"` (`0800D446`) trong vùng dữ liệu
   scatter `0x0800D360`; **không có** `delay/distance/phase/sample/speaker`… (không dùng
   được cho r34/r35).
5. **Template flash**: `38 00 f4 01` chỉ xuất hiện ở 10 template block Bank04 (2 lần/block:
   r34[2:6], r35[2:6]) + 2 template block Bank03 (record 0x110); `a4 01 38 00` chỉ ở 10
   r35 Bank04 template; `20 03 38 00` chỉ ở 2 Bank03 template.
6. **Trap cần tránh:** trong handler A1 `0800A1A0` (group 09) có chuỗi so sánh
   `0800A4DE: cmp r6,#0x22` / `0800A4E2: cmp r6,#0x23` → nhánh `0800A8B8`/`0800A8CA`:
   ghi 1 byte vào global `0x20000276`/`0x20000277` rồi gọi `08006B48(0x342/0x343, ptr, 1)`
   (ghi EEPROM 1 byte). Đây là **record 0x22/0x23 của group 09 (settings)**, KHÔNG phải
   r34/r35 của group 04 / Bank 04. Tương tự `cmp r6,#0x38` ở `0800A4E8` cũng thuộc group 09.

### 4.2 Đường USB A1 group 04 (ghi r34 = record 0x22, r35 = record 0x23)

Call chain (VA từ `listing.tsv`):

```
080097A4  app_dispatch_completed_frame
 ├─ 0800980E  bl 0800802C   (A2 -> app_a2_dispatch)
 └─ 0800981C  bl 0800A1A0   (A1 -> app_a1_dispatch)
      ; tham số từ frame: r0=frame[6], r1=frame[7]=group->r12, r2=frame[8]=block->r6,
      ; r3=frame[9]=record->r7, [sp]=len(frame[12:14])->r4; payload=frame[14..] (0x20000400)
      0800A1CE..0800A1D8: cmp r12,#3 / #4 / #9
         group 04 -> 0800A2D8: b 0800A368
      0800A368..0800A37A  bounds: block r6 <= 0x0A ; record r7 <= 0x24
                          r11 = 37*block  (= block*296/8)
      0800A3F4..0800A410  copy loop: dest r1 = 0x20000DA6 + r11<<3 + r7<<3
                                          = B(block) + record*8
                          for r0 in 0..len-1: [r1+r0] = byte [0x20000400 + r0]
      --- không có nhánh riêng cho record 0x22/0x23 ---
      0800A412..0800A414  nếu record == 0x24 (r36) -> chỉ trả lời ACK (0800A3A2)
      0800A416..0800A41A  r8 = 0x20 << block  (dirty mask)
      0800A41E..0800A420  if len <= 8 -> single-record path (0800A460)
      --- single record ---
      0800A460..0800A4B6  080098EC(4, block, record)  (gửi USART2; hoặc qua nhánh gate
                          0x200001C1 nếu [sp+0x6C]==1 tại 0800A4A4..0800A4B0)
      0800A470..0800A4A2  dirty: 0x20000200=0, 0x200001D8=1, 0x200001F4=0,
                          0x20000238 |= 0x20<<block;
                          0x200001D9=1, 0x200001F6=0;
                          pending triple 0x200001E4/E5/E6 = 4 / block / record
      --- len > 8 ---
      0800A422..0800A45A  gate 0x200001C1=1; loop r4=0..0x23: 080098EC(4,block,r4);
                          gate=0; dirty block (mask)
      0800A3A2..0800A3B0  dựng ACK 0x51 (0800982C)
```

- Kết luận: **generic copy cho mọi record 0..0x24**; r34 (`0x22`) và r35 (`0x23`) được ghi
  nguyên 8 byte vào `B(block)+0x110` / `+0x118`, rồi gửi nguyên sang USART2
  `080098EC(4,block,0x22/0x23)`. **Không clamp/scale/so sánh/validate nội dung.**
  **verified (static)**.
- Ghi chú static: bound block `<= 0x0A` cho phép block 10 (ngoài 10 block 0..9) — lỗi biên
  có sẵn (không liên quan r34/r35).

### 4.3 Đường USB A2 selector 0x77 (đọc block)

```
080097A4 -> 0800980E bl 0800802C   (r0=frame[6]=slot, r1=frame[7]=group, r2=frame[8]=block,
                                    r3=frame[9]=selector)
  0800804E..08008054: group 3 -> 08008082 ; group 4 -> 08008122 -> 080081E8
  080081E8..080081F6: r0 = 37*r4 ; r7 = 0x20000DA6 + r0<<3 = B(block)
                      r10 = 0x128 = 296
  080081FC..080081FE: cmp r3,#0x77 -> 0800822A
  0800822A..0800823C: nếu slot(r6)==0 -> loop r0=0..0x127:
                        reply[0x0E+r0] = [r7+r0]     (copy 296 byte raw RAM)
                      strh len=0x128
  08008240..08008284: slot 1..6 hợp lệ (08007C34) -> đọc 296 byte EEPROM
                      0x9A0 + slot*0x1120 + block*0x128 (08006A10 app_eeprom_read) raw
  08008286..080083BE: slot không hợp lệ -> đọc 296 byte từ template Bank04
                      0x0800C58E + block*0x128 (con trỏ 0x08008454..0x08008478) raw
  08008320 / 08008328: set type 0x53, gọi 0800982C
```

- Nhánh group 03 (**288 byte**, selector 0x77): `08008092..08008118`; template Bank03
  `0800D11E`/`0800D23E` (raw).
- Kết luận: A2 0x77 trả nguyên 296 byte block (gồm r34/r35), không sửa byte.
  **verified (static)**.

### 4.4 USART2, bulk, startup probe

- **Serializer `080098EC`** (`app_build_5A_uart_frame`): group 04 (`08009986..0800999A`):
  `r0 = 37*block` (`r8=block`), `r0<<=3` (=block*296), `+ 0x20000DA6` (literal `080099FC`),
  `+ record*8` (`r6<<3`), rồi `ldrb r7,[r0,r5]` cho `r5=0..7`; XOR & gửi qua `08009A4C`
  (USART2 `0x40004400`, literal `08009A6C`). **Không scale/clamp/mask, không nhánh riêng cho
  r34/r35.** **verified (static)**.
- **Bulk `080089E0`**: `08008A1C..08008A3C` hai vòng lồng: block `r5=0..9` (`cmp r5,#0xa`),
  record `r4=0..0x23` (`cmp r4,#0x24`), mỗi cặp gọi `080098EC(4, block, record)` tại
  `08008A24` (delay 10 giữa các record). ⇒ bulk gửi **10×36 = 360 record**, gồm r34 & r35
  (`0x22`, `0x23`). **verified (static)**.
- **Startup probe `08008E94`**: gửi `04/0/31` (r31 block 0) rồi chờ marker `0x200001C0`;
  không liên quan r34/r35.
- **A2 "apply block"** (`080084B2..080084D6`): phát lại 36 record 04/block/0..0x23 từ RAM
  (delay 2/record) — gồm r34/r35; không sửa.
- Nhánh `A1 09 40` (`0800A962..0800A9B4`) chỉ copy 50 byte vào `0x200019A6` và gửi lại
  `04/r/0x1F` (r31) cho block 0..5 — không đụng record 0x22/0x23.

### 4.5 EEPROM / template

- **`080073F8` (`app_preset_block_io`)**: `08007402..08007416` tính offset slot
  `0x400 + slot*0x1120`; `0800741C..0800744E` dựng con trỏ 10 block `+0x128*i`; các nhánh
  chép **nguyên block 0x128 byte** hoặc **chép 8 byte tại `record*8`** (ví dụ
  `0800751C..08007550`, `08007558..`, `080074EA..08007506`). Không đọc/diễn giải field.
  **verified (static)**.
- **Template**: bảng con trỏ `08008454..08008478` & `0800799C..080079C0` → `0x0800C58E + i*0x128`;
  `08006BC4` (`app_restore_settings`, factory default) gọi `080073F8(2, slot)` để ghi template
  vào EEPROM; `08007370` (`app_select_preset`) gọi `080073F8(1, slot)` (EEPROM→RAM) hoặc
  `(3, slot)` (template→RAM) rồi `080089E0` bulk. Tất cả raw. **verified (static)**.
- Vì vậy r34/r35 tới/đi EEPROM, template, RAM, USB, USART2 đều **nguyên byte**.
  **verified (static)**.

### 4.6 Panel UART1 (`0800AAA4` = `app_auxiliary_commands`)

**A1 (ghi) — entry `0800B194..0800B1CA`**: `frame[1]`→r12; nếu `>= 0x24` → nhánh lỗi
`0800B2C8`; còn lại TBB tại `0800B1CC` (36 mục `0x00..0x23`, giải mã bằng `r34_tbb.py`):

| Sub | Target | Việc làm (tóm tắt) | Chạm Bank04? |
|---|---|---|---|
| 0x00 | `0800B8A2` | pop/return (no-op) | không |
| 0x01 | `0800B1F4` | `08007370` chọn/nạp preset (slot từ frame) | gián tiếp load cả block (raw), không chạm riêng r34/r35 |
| 0x02 | `0800B24C` | ghi `G0+0 = frame[3]`, mirror `0x20000002`, lưu 8B EEPROM `0x390`, gọi mode switch `0800A0C0` | không |
| 0x03 | `0800B2B8` | `strh` vào `G1+0` (`0x200019E0`), gửi `09/0/1` | không |
| 0x04 | `0800B334..0800B360` | ghi `r31+2` cho block 4 & 5 = `frame[3]×10` (kernel `0800B336..0800B346`), gửi `04/4/31`, `04/5/31` | chỉ `+0xFA` |
| 0x05..0x23 | `0800B428`, `0800B75E..0800B7FA` → `0800AB58` | `r31+2 ±1` (clamp 0..600) cho block = sub−0x0B; gửi `04/block/31` | chỉ `+0xFA` |

⇒ **Không sub nào ghi/đọc `0x110..0x11F`**; không có sub delay/phase. **verified (static)**.

**A2 (đọc) — entry `0800ADF8..0800AE06`**: TBB `0800AE0A` (8 mục) + so sánh `0x0F..0x12`,
`0x0E`, `0x23`, `0x51`:
- `0x00/0x05/0x06/0x07` → `0800AE38` (trả mã lỗi `55 55 55 DD 04 52 56 A5`);
- `0x01` → `0800AE6C`: đọc bảng block 15 byte `0x20001936`; `0x02` → `0800AF1C`: đọc `G0`
  (`0x200019D8`); `0x03` → `0800AF84`: đọc `G1` (`0x200019E0`); `0x04` → `0800B002`:
  đọc `r31+2` (`0x20001340`) rồi `÷10` (`0800B04E`) trả 2 byte;
- `0x0E` → `0800AF02` / `0x0F,0x10,0x11,0x12` → `0800AF06/08/0800B0C2` → `0800AD54`
  (`r31+2` block = sub−0x0B, `÷10` `0800ADB0`); `0x23` → `0800B0D2` (đọc `G1+3`…);
  `0x51` → `0800B14A` (bản tin 5 byte).
- Không nhánh nào đọc `0x110..0x11F`. **verified (static)**.
- "Delay" duy nhất trong panel handler là hàm busy-wait `0800614E(n)` (vòng lặp phần mềm),
  không phải delay âm thanh.

---

## 5. Ứng viên giải nghĩa — tổng hợp mức tin cậy

| Ứng viên | Bằng chứng dữ liệu | Bằng chứng firmware | Kết luận |
|---|---|---|---|
| r34[0] = **speaker/channel type id** (1..6) | nhỏ, enum, lặp; khác template vs preset; không đổi theo mode; H9/H10 mode02 id 6/5 trùng 2 kênh sub | Không consumer; chỉ raw copy | **unverified (data-based/peer)**; loại trừ "id kênh duy nhất", "padding", "mute" |
| r34[0] = **group/preset-bank id** | như trên; id 5/6 không bất biến (template: H5=5,H6=6 full-range) | Không consumer | **unverified**; không phân biệt được với enum loa |
| 420/56/500 = **delay/time-alignment** (mẫu @48k) | 56→0.400 m, 420→3.001 m tròn bất thường; nhưng 500→3.573 m không tròn; 420/56/500 không biến thiên theo kênh | Không có consumer/công thức/đơn vị; không có 48000/343 trong code | **unverified (data-based/peer)**; nếu đúng thì là hằng *khung* (bound/default), không phải per-kênh đã cân chỉnh |
| 420/56/500 = **distance (cm/mm) hoặc 0.1 ms** | cm: 4.20/5.00/8.00 m tròn, 0.56 m không; 0.1 ms: 42/50/80 ms tròn, 5.6 ms không | Không có consumer | **unverified (peer)** |
| r35 dd = **enable/mute/phase** | dd=1 có cả kênh nghe được lẫn im (mode04); mode02 dd=0 có kênh nghe được; template dd=0 | Không consumer; chỉ 0/1 | **không phải mute/enable** theo dữ liệu; ngữ nghĩa **unverified (data-based/peer)** |
| dạng B = **"chưa cấu hình"/delay tắt** cho kênh sub mode02 | chỉ H9,H10 mode02 — đúng 2 kênh sub (r32 LPF=100) | Không consumer | **unverified (data-based/peer)** |
| r34[6]=1 / r35[6]=0 / r34[7]=0 | hằng ở mọi mẫu (r34[6] khác Bank03 tpl=0) | Không consumer | **verified (static)** giá trị; ngữ nghĩa **unverified** |
| r34/r35 = **preset/cấu hình riêng của DSP peer** | được bulk gửi 10×36 record, gửi lại sau mỗi lần A1 ghi / apply | Serializer raw; không có firmware peer | **không thể vượt quá "opaque pass-through"** |

---

## 6. Những gì chưa xác minh được và vì sao

1. **Ngữ nghĩa vật lý/đơn vị của 420/56/500 và id 1..6**: firmware MCU không có consumer,
   không có hằng số/chuỗi/bảng tra nào; firmware DSP peer không nằm trong `flash_64k.bin`.
   ⇒ mọi gán nghĩa là **unverified (data-based/peer)**.
2. **dd và dạng B**: chỉ có tương quan theo preset (2 snapshot mode02/mode04 + template) và
   theo 2 kênh sub mode02; không có code nào đọc các byte này.
3. **Liên hệ id 5/6 ↔ G2 / 0x355**: không có đường static nào (verified static là *không*
   liên hệ); không thể suy từ "giá trị trùng" (G2 = `06 0C 0F 12 16 17`).
4. **Cách kiểm chứng cần thiết (không thực hiện trong task này)**: cần (a) firmware/dump
   phía DSP peer, hoặc (b) capture USART2 khi ghi thử A1 group 04 record 0x22/0x23 với
   các giá trị khác nhau + quan sát âm học, hoặc (c) snapshot app có nhãn UI tương ứng
   (distance/delay/type…) để đối chiếu. Chỉ phân tích tĩnh không thể chốt.
5. **Hạn chế dữ liệu**: chỉ có 2 preset (mode02, mode04) + template; không có mode 00/01/03/05;
   Bank 03 runtime = 0 nên không có mẫu Bank03 runtime để so sánh.

---

## 7. Bảng tra nhanh địa chỉ chính

| Chức năng | VA | Ghi chú |
|---|---|---|
| A1/A2 dispatcher (USB) | `080097A4`; gọi A2 `0800980E`, A1 `0800981C` | frame: [4] type, [7] group, [8] block, [9] record/selector, [12:14] len, [14..] payload |
| A1 handler (`app_a1_dispatch`) | `0800A1A0` | group 04 nhánh `0800A2D8` → `0800A368` |
| A1 group04 copy raw | `0800A3F4..0800A410` | dest `B(block)+record*8`, nguồn `0x20000400` |
| A1 group04 bounds | `0800A368..0800A370` | block `<=0x0A`, record `<=0x24` |
| A1 group04 r36 no-send | `0800A412..0800A414` → `0800A3A2` | record 0x24 chỉ ACK |
| A1 group04 single-record send | `0800A460..0800A4B6` (`080098EC` tại `0800A46C`/`0800A4B0`) | sau đó dirty/pending `0800A470..0800A4A2` |
| A1 group04 bulk-of-block send | `0800A422..0800A45A` | record 0..0x23; `0x200001C1` gate |
| A2 handler (`app_a2_dispatch`) | `0800802C` | group 04 nhánh `08008122` → `080081E8` |
| A2 group04 selector 0x77 | `080081FC` → `0800822A..0800823C` | copy 296 byte raw từ `B(block)` |
| A2 group04 slot 1..6 (EEPROM) | `08008240..08008284` (`08006A10`); slot lỗi → template `08008286..080083BE` | `0x9A0+slot*0x1120+block*0x128` |
| A2 group03 template read | `08008082..08008118`; `0800D11E`/`0800D23E` | 288 byte, stride `0x120` |
| USART2 serializer | `080098EC` (group 04: `08009986..0800999A`) | 8 byte raw, `08009A4C`→`0x40004400` |
| Bulk 10×36 record | `080089E0`; loop `08008A1C..08008A3C` | gửi 04/block/0..0x23 |
| Startup probe | `08008E94` | gửi `04/0/31` |
| EEPROM block/record I/O | `080073F8` | copy block 0x128 hoặc 8 byte record; slot `0x400+slot*0x1120`, block `+0x5A0` |
| Template pointers | `08008454..08008478`, `0800799C..080079C0` | → `0x0800C58E + i*0x128` |
| Select preset / factory | `08007370`, `08006BC4` | gọi `080073F8(1/3)` / `080073F8(2)` |
| Panel UART1 handler | `0800AAA4`; A1 entry `0800B194`, TBB `0800B1CC`; A2 entry `0800ADF8`, TBB `0800AE0A` | không chạm 0x110..0x11F |
| Panel r31+2 paths | `0800B334`, `0800AB58`, `0800AC60`, `0800AD54`, `0800B00A` | chỉ `+0xFA`, ×10/÷10/clamp 600 |
| Busy-wait | `0800614E` | delay phần mềm, không phải delay âm thanh |

---

## 8. Script offline đã chạy (chỉ đọc file local, không USB/UART)

| Script | Nội dung |
|---|---|
| `r34_scan.py` | quét displacement `0x110..0x11F (+i*0x128)`, hằng `0x1A4/0x1F4/0x38/0x500`, absolute refs trong Bank04 |
| `r34_refs.py` | map refs tuyệt đối trong Bank04 → (block, record) |
| `r34_tbb.py` | giải mã TBB A1 `0800B1CC` (36 mục) & A2 `0800AE0A` (8 mục) |
| `r34_strings.py`, `r34_strings2.py`, `r34_constants.py` | chuỗi ASCII trong flash + immediate đáng chú ý (48000/343/420/56/500/0x320) |
| `r34_patterns.py`, `r34_templates.py` | tìm mọi occurrence `38 00 f4 01`, `a4 01 38 00`, `20 03 38 00`; cluster template |
| `r34_flashmap.py`, `r34_region_parse.py`, `r34_ptrs.py`, `r34_bank03_dump.py`, `r34_bank03_diff.py` | template Bank04/Bank03, con trỏ, so sánh 2 block Bank03 |
| `r35_dump.py` | dump r34/r35 3 nguồn (hex + u16), kiểm SHA, kiểm cấu trúc, dạng A/B, dd, id |
| `r35_math.py` | tính ứng viên đơn vị (mẫu@48k/44.1k, cm, 0.1 ms, µs, mẫu↔mét) |
| `r35_cross.py` | H7 vs H8 (mode04), tổng hợp id/r31/r32/r33 từng block 2 mode |

Cách chạy lại: `python3 r34_scan.py`, `python3 r35_dump.py`, … (từ thư mục gốc workspace;
tất cả chỉ đọc, không ghi thiết bị, không sửa file dữ liệu).
