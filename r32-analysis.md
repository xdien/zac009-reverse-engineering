# ZAC-009 (MLPH-EV1.03) — Giải mã record r32 (offset 0x100) trong Bank 04

Phạm vi: **chỉ phân tích tĩnh/offline**. Không gửi lệnh USB/UART, không ghi thiết bị,
không factory reset, không flash, không dùng app/UI/mạng. Nguồn đã đọc:

| Nguồn | Giá trị dùng trong báo cáo |
|---|---|
| `input/flash_64k.bin` | SHA-256 `97a5085c…b2386`; template Bank 04 tại `0x0800C58E + i*0x128` |
| `verified-run/evidence/listing.tsv` | SHA-256 `1deaab52…6819`; mọi địa chỉ VA là VA trong image |
| `verified-run/evidence/decompiled/` + `verified-run/function_map.csv` | đối chiếu listing; ưu tiên listing khi lệch |
| `python-zac009/export-01/bank-04.bin` | mode 02, SHA-256 `f11f8713…ad72` |
| `preset-mode4/bank-04.bin` | mode 04, SHA-256 `7f615bd0…1a0e` |
| `backup-20261222-203654/manifest.json` | mode 02; 10/10 block giống hệt `export-01` từng byte |
| `r31-analysis.md`, `preset-analysis.md` | phương pháp/record layout đã xác minh trước đó |

Quy ước độ tin cậy:

- **verified (static)**: thấy trực tiếp trong instruction/byte firmware MCU.
- **unverified (data-based)**: suy ra từ quan hệ giữa giá trị export/template/backup;
  không có consumer trong firmware MCU chứng minh.
- **unverified (peer)**: muốn chốt phải có firmware/khai thác phía DSP peer; không có
  trong `flash_64k.bin`.

Vị trí: `B(i) = 0x20000DA6 + i*0x128`, `i = 0..9` (H1..H10); r32 nằm tại
`B(i)+0x100..0x107` (record 32, `0x20`, 8 byte). EEPROM slot s:
`0x400 + s*0x1120 + 0x5A0 + i*0x128 + 0x100 = 0x9A0 + s*0x1120 + i*0x128 + 0x100`.
Template: `0x0800C58E + i*0x128 + 0x100` (đã kiểm bảng con trỏ `0x0800799C..0x080079C0`
và `0x08008454..0x08008478`, mỗi ô trỏ `0x0800C58E + i*0x128`).

---

## 1. Kết luận ngắn

1. **r32 là record pass-through hoàn toàn ở firmware MCU.** Không có bất kỳ instruction
   nào đọc/ghi riêng field r32 (không có consumer, không so sánh, không scale, không
   clamp, không lookup table, không kiểm tra `fs/2`). MCU chỉ sao chép nguyên 8 byte qua
   USB A1/A2, template, EEPROM và gửi nguyên qua USART2 cho peer DSP.
2. **Panel UART1 không có lệnh nào cho r32/crossover.** Toàn bộ subcommand A1/A2 chỉ
   động tới G0/G1/G2, chọn preset, mode, và **r31+2 (`+0xFA`, mức/volume)**; không có
   lệnh nào đọc/ghi `+0x100..+0x107`.
3. **Bố cục field nhìn từ dữ liệu (unverified (data-based), ngữ nghĩa vật lý
   unverified (peer)):** record trông như 4 trường `u16 LE`:
   `[0:2] = freq A`, `[2:4] = mã/giá trị filter A`, `[4:6] = freq B`,
   `[6:8] = mã/giá trị filter B`.
   - `[0:2]` nhận `20, 60, 1000` → ứng viên **HPF frequency** (Hz).
   - `[4:6]` nhận `100, 16000, 20000` → ứng viên **LPF frequency** (Hz).
   - Không có ×10/÷10: `20000` đã là `0x4E20`; nếu ×10 thì 20000 Hz phải lưu
     `200000` (không vừa `u16`). Các giá trị đúng đều là tần số Hz thông dụng
     (`20, 60, 100, 1000, 16000, 20000`). **Đơn vị Hz là unverified (data-based/peer)**;
     MCU không có phép quy đổi nào.
   - `[2:4]` và `[6:8]` ở mọi mẫu Bank 04 chỉ là `0x0100` hoặc `0x0300`
     (bytes `00 01` / `00 03`); byte 2 và byte 6 **luôn 0x00**, byte 3 == byte 7
     trong toàn bộ 30 mẫu Bank 04 + 10 template. Đây là 2 field song song cho 2 filter
     (HPF/LPF) dùng cùng mã/giá trị; **chưa thể phân biệt** giữa:
     - `u16 LE` = `256`/`768` (ví dụ fixed-point Q8.8: `1.0`/`3.0`), hay
     - `u8` tại byte 3/7 = `1`/`3` (mã type/slope/order/enable) với byte 2/6 đệm 0.
     Không có bảng/hằng số `0x100`/`0x300` nào liên quan trong MCU.
4. **Không có bằng chứng MCU cho enable/Q/slope/filter family.** Mọi tên gọi
   "HPF/LPF frequency", "slope/order/type", "Q", "enable" đều là **unverified (peer)**
   ở phía DSP. Dữ liệu chỉ cho thấy 2 giá trị mã `1`/`3` (hoặc `0x0100`/`0x0300`).
5. **Mode 04 khác template không phải do chuyển mode `A1 09 02`.** Đường mode switch
   `0800A0C0` không ghi block; r32 bị thay bởi dữ liệu preset đã sửa (qua USB A1 group
   04 record `0x20` hoặc preset slot EEPROM khác) — đường cụ thể **unverified
   (data-based)**. MCU không tự sinh giá trị r32 theo mode.
6. **H8 "sub" và H9 mode04 không giải thích được bằng r32.**
   - H8 mode04 có r32 giống hệt H7/full (`60,256,16000,256`); khác biệt duy nhất của H8
     so với H7 là `r34[0]` (đã ghi trong `preset-analysis.md`).
   - H9 mode04 `(20,768,20000,768)` = về lý thuyết gần như full-range, không có LPF
     100 Hz; quan sát "sub 40–250 Hz" phải đến từ xử lý khác (peer DSP/EQ/loa vật lý/
     kênh không nối) — **unverified (peer)**.

---

## 2. Bảng field layout r32 (8 byte, offset record 0x100)

Có hai cách đọc tương đương về mặt dữ liệu; MCU không phân biệt được vì không có
instruction nào đọc từng field.

| Byte | Kiểu đề xuất | Giá trị quan sát | Ý nghĩa kết luận | Bằng chứng firmware | Tin cậy |
|---|---|---|---|---|---|
| `+0` | low byte `u16 LE [0:2]` | `0x14`(20), `0x3C`(60), `0xE8`(1000) | **HPF freq (đề xuất)**, Hz, raw integer | Không có access riêng; chỉ generic copy: USB A1 `0800A3F4–A410`, USB A2 `0800822A–0823A`, serializer `08009986–0800999A`, EEPROM `080074EA–08007516` | **verified (static)** pass-through; **unverified (data-based/peer)** là HPF/Hz |
| `+1` | high byte `u16 LE [0:2]` | `0x00` (mode02 H6 `0x03` → 1000) | Cùng field với `+0` | Như trên (đọc 8 byte nguyên) | verified (static) pass-through; unverified (peer) |
| `+2` | `u8` (hoặc low byte `u16 [2:4]`) | Luôn `0x00` (30 mẫu Bank04 + 10 template; Bank03 template cũng 0) | Không xác định; byte đệm / low byte luôn 0 | Không access riêng; generic copy | verified (static) luôn 0 trong dữ liệu; ngữ nghĩa **unverified** |
| `+3` | `u8` (hoặc high byte `u16 [2:4]`) | `0x01` hoặc `0x03`; **luôn == byte `+7`** | Ứng viên **filter type / slope / order / Q** cho HPF; `0x01` vs `0x03`; nếu đọc u16 `[2:4]` = `0x0100` (256) / `0x0300` (768) | Không có access riêng/so sánh/bảng tra trong toàn image; chỉ generic copy | **unverified (data-based)** layout; **unverified (peer)** ngữ nghĩa 1 vs 3 |
| `+4` | low byte `u16 LE [4:6]` | `0x64`(100), `0x80`(16000? low=0x80), `0x20`(20000 low=0x20) | **LPF freq (đề xuất)**, Hz, raw integer | Không có access riêng; generic copy (như trên) | **verified (static)** pass-through; **unverified (data-based/peer)** là LPF/Hz |
| `+5` | high byte `u16 LE [4:6]` | `0x00`(100), `0x3E`(16000), `0x4E`(20000) | Cùng field với `+4` | Như trên | verified (static) pass-through; unverified (peer) |
| `+6` | `u8` (hoặc low byte `u16 [6:8]`) | Luôn `0x00` (30 mẫu + template) | Không xác định; byte đệm / low byte luôn 0 | Không access riêng; generic copy | verified (static) luôn 0; ngữ nghĩa **unverified** |
| `+7` | `u8` (hoặc high byte `u16 [6:8]`) | `0x01` hoặc `0x03`; **luôn == byte `+3`** | Ứng viên **filter type / slope / order / Q** cho LPF; `0x01` vs `0x03`; u16 `[6:8]` = `0x0100`/`0x0300` | Không access riêng/bảng tra; chỉ generic copy | **unverified (data-based)** layout; **unverified (peer)** ngữ nghĩa |

Ghi chú cấu trúc:

- Cách đọc `4 × u16 LE` cho `(hp_freq, 0x0100/0x0300, lp_freq, 0x0100/0x0300)` là gọn
  nhất: byte 2/6 luôn 0 nên `[2:4]`, `[6:8]` chỉ có bit 8 (hoặc bit 8+9) bật.
- Cách đọc `u16 freq + u8 đệm + u8 type` cũng khớp tuyệt đối dữ liệu; không có căn cứ
  static để chọn.
- Các giá trị `0x0100 = 256` và `0x0300 = 768`: không có bảng lookup/hằng số `0x300`
  hay `0x100` liên quan trong MCU (đã quét listing; các hằng `#0x100` chỉ thuộc bitmap,
  NVIC `0xE000E100`, bộ đệm USB/timer; `#0x300` chỉ là bitmask `0x3000`/`0x300000`).
  Vì vậy **không thể** gọi `1` = 12 dB/oct hay `3` = 24 dB/oct hay Butterworth/Linkwitz
  từ firmware; đó là **unverified (peer)**.
- `byte 3 == byte 7` trong 30/30 mẫu Bank04 + 10 template: 2 filter HPF/LPF dùng cùng
  một mã/slope/Q; thanh ghi 2 field song song. (Bank03 template có `+3/+7 = 0`; xem §3.4.)

---

## 3. Bảng giá trị 3 nguồn và nhận xét

### 3.1 Mode 02 / Mode 04 / Template (raw hex + u16 LE)

| Block | Mode 02 (`export-01` = backup) | Mode 04 (`preset-mode4`) | Template flash (`0x0800C58E+i*0x128+0x100`) |
|---|---|---|---|
| 0 (H1) | `14 00 00 01 80 3e 00 01` = (20,256,16000,256) | `3c 00 00 01 80 3e 00 01` = (60,256,16000,256) | `14 00 00 01 20 4e 00 01` = (20,256,20000,256) |
| 1 (H2) | `14 00 00 01 80 3e 00 01` = (20,256,16000,256) | `3c 00 00 01 80 3e 00 01` = (60,256,16000,256) | `14 00 00 01 20 4e 00 01` = (20,256,20000,256) |
| 2 (H3) | `14 00 00 01 80 3e 00 01` = (20,256,16000,256) | `3c 00 00 01 80 3e 00 01` = (60,256,16000,256) | `14 00 00 01 20 4e 00 01` = (20,256,20000,256) |
| 3 (H4) | `14 00 00 01 80 3e 00 01` = (20,256,16000,256) | `3c 00 00 01 80 3e 00 01` = (60,256,16000,256) | `14 00 00 01 20 4e 00 01` = (20,256,20000,256) |
| 4 (H5) | `14 00 00 01 64 00 00 01` = (20,256,100,256) | `3c 00 00 01 80 3e 00 01` = (60,256,16000,256) | `14 00 00 01 20 4e 00 01` = (20,256,20000,256) |
| 5 (H6) | `e8 03 00 01 80 3e 00 01` = (1000,256,16000,256) | `3c 00 00 01 80 3e 00 01` = (60,256,16000,256) | `14 00 00 01 20 4e 00 01` = (20,256,20000,256) |
| 6 (H7) | `3c 00 00 01 80 3e 00 01` = (60,256,16000,256) | `3c 00 00 01 80 3e 00 01` = (60,256,16000,256) | `14 00 00 01 20 4e 00 01` = (20,256,20000,256) |
| 7 (H8) | `3c 00 00 01 80 3e 00 01` = (60,256,16000,256) | `3c 00 00 01 80 3e 00 01` = (60,256,16000,256) | `14 00 00 01 20 4e 00 01` = (20,256,20000,256) |
| 8 (H9) | `14 00 00 01 64 00 00 01` = (20,256,100,256) | `14 00 00 03 20 4e 00 03` = (20,768,20000,768) | `14 00 00 01 20 4e 00 01` = (20,256,20000,256) |
| 9 (H10) | `14 00 00 01 64 00 00 01` = (20,256,100,256) | `3c 00 00 01 80 3e 00 01` = (60,256,16000,256) | `14 00 00 01 20 4e 00 01` = (20,256,20000,256) |

`export-01` và 10 block backup 2026-12-22 20:36:54 giống hệt nhau 10/10 block (kiểm
byte-by-byte bằng `r32_dump.py`; khớp SHA).

### 3.2 Nhận xét dữ liệu

- Tập giá trị theo field:
  - `u16[0]`: mode02 `{20,60,1000}`, mode04 `{20,60}`, template `{20}`.
  - `u16[1]`: mode02/template `{256}`, mode04 `{256,768}` (chỉ H9 = 768).
  - `u16[2]`: mode02 `{100,16000}`, mode04 `{16000,20000}`, template `{20000}`.
  - `u16[3]`: mode02/template `{256}`, mode04 `{256,768}` (chỉ H9 = 768).
- Byte 2 và byte 6 luôn `0x00`; byte 3 == byte 7 tất cả 30 mẫu Bank04 + 10 template.
- Mode 02 so với template: khác chủ yếu byte 4–5 (LPF `16000`/`100` thay vì `20000`);
  thêm byte 0–1 ở H6 (`1000`), H7/H8 (`60`). Đây là preset đã chỉnh, không phải template.
- Mode 04 so với template: H1–H8,H10 đổi HPF `20→60` và LPF `20000→16000`; H9 giữ
  HPF `20`/LPF `20000` nhưng đổi mã `256→768` (byte 3/7). Toàn bộ khác biệt nằm trong
  dữ liệu record, không có code MCU nào sinh ra các giá trị này.
- H9 mode 04 `(20,768,20000,768)`: nếu đọc là HPF/LPF thì đây là cấu hình gần như
  full-range (HPF 20 Hz, LPF 20 kHz) với mã filter khác (`3`). Quan sát "H9 sub 40–250
  Hz" **mâu thuẫn** với LPF=20000 nếu chỉ dựa vào r32; khả năng H9 bị lọc bởi đường
  khác (EQ r00–r30 riêng của H9, peer DSP, hoặc loa/hardware) — **unverified (peer)**.
- H8 "sub" mode 04 có r32 giống H7/full; do đó r32 không phải nguồn phân biệt sub/full
  trong preset này. (Chỉ `r34[0]` khác H7/H8 theo `preset-analysis.md`.)
- Template `(20,256,20000,256)` xuất hiện đều 10 block; đây là giá trị factory trong
  flash, được `08006BC4` ghi vào các slot EEPROM khi EEPROM chưa khởi tạo (xem §5).

### 3.3 Vì sao Mode 02 `[2]=100` (sub?) và H6 `[0]=1000`?

Dữ liệu mode 02 có các kết hợp hợp lý với HPF/LPF:
- H5, H9, H10 `(20,100)` → HPF 20 Hz, LPF 100 Hz: dải sub/thấp, phù hợp output sub.
- H6 `(1000,16000)` → bandpass 1–16 kHz: có thể tweeter/high satellite.
- H7/H8 `(60,16000)` → bandpass 60 Hz–16 kHz.
- H1–H4 `(20,16000)` → bandpass rộng.

Đây chỉ là **unverified (data-based)**; MCU không kiểm/không dùng các giá trị này.

### 3.4 Dữ liệu Bank 03 (chỉ tham khảo, không cùng layout)

Template Bank 03 (5 block × 288 byte, `0x0800D23E`/`0x0800D11E`, như script
`r31_bank03.py`) có r32 = `14 00 00 00 20 4e 00 00` = u16 `(20, 0, 20000, 0)` ở cả
5 block: freq giống template Bank04 nhưng byte 3/7 = 0 thay vì 1. Như `r31-analysis.md`
đã cảnh báo, layout Bank 03 khác Bank 04 (block 288 byte, r31 khác), nên chỉ ghi nhận
như quan sát phụ — **unverified (data-based)**, không suy ra ngữ nghĩa 0/1/3.

---

## 4. Trả lời trực tiếp: HPF/LPF, đơn vị, filter type/slope, encode

### 4.1 HPF/LPF nằm ở đâu, đơn vị gì?

- Ứng viên mạnh nhất (data-based):
  - **HPF frequency** = `u16 LE` tại `r32+0..+1` (tức `B(i)+0x100..0x101`).
  - **LPF frequency** = `u16 LE` tại `r32+4..+5` (tức `B(i)+0x104..0x105`).
- Đơn vị: **Hz trực tiếp (raw integer)**, không ×10/÷10. Căn cứ data: các giá trị
  `20, 60, 100, 1000, 16000, 20000` khớp thang tần số Hz; nếu là ×10 thì `20000 Hz`
  phải lưu `200000` vượt quá `u16`, còn `20 Hz` sẽ lưu `200` — không khớp dữ liệu.
  Firmware MCU không có bất kỳ phép nhân/chia nào cho r32, nên bản thân đơn vị chỉ là
  **unverified (data-based)** ở MCU, và **unverified (peer)** về cách DSP dùng.
- Range/clamp: **không có clamp hay kiểm tra range nào trong MCU**. USB A1 có thể ghi
  bất kỳ 8 byte nào; template dùng `20..20000`; không tìm thấy hằng `0x4E20`/`0x3E80`/
  `0x5DC0`/`0xBB80` gắn với Bank 04 (hằng `#0x4E20` tại `0800C216` là ngưỡng đếm timer
  trong main loop `0x2000000A/0x2000000C`, không phải r32).

### 4.2 Filter type / slope / order / Q / enable?

- Nằm ở `r32+2..+3` (cho một filter) và `r32+6..+7` (cho filter kia). Trong toàn bộ
  mẫu Bank 04 chỉ có:
  - bytes `+2,+3 = 00 01` → `u16 LE = 0x0100 = 256`; hoặc byte `+3 = 1`.
  - bytes `+2,+3 = 00 03` → `u16 LE = 0x0300 = 768`; hoặc byte `+3 = 3`.
  - bytes `+2` và `+6` luôn `0x00`.
- **Không có bảng lookup, không có hằng số `256/768` hay `0x100/0x300` trong MCU**
  gắn với Bank 04; MCU không đọc các byte này. Vì vậy:
  - Không thể chứng minh `1`/`3` là slope (6/12/18/24 dB/oct), order, Butterworth/
    Linkwitz-Riley, hay enable/filter family.
  - Nếu đọc `u16` theo kiểu fixed-point 8.8, `0x0100 = 1.0`, `0x0300 = 3.0` (có thể là
    Q); nhưng **unverified (peer)**.
  - Nếu đọc `u8` tại byte 3/7, `1`/`3` là mã enum; byte 2/6 có thể là đệm 0.
  - Không có field enable riêng được xác minh. Nếu `0` (Bank03 template) = tắt filter
    thì đó chỉ là suy đoán; trong Bank04 template/mode02/mode04 mọi block đều có mã
    khác 0 (1 hoặc 3), nên không có mẫu "tắt" trong Bank04 để kiểm chứng.
- Tại sao `[1] == [3]` luôn (tức u16 `[2:4] == [6:8]`): vì byte 2 và byte 6 đều luôn
  0, còn byte 3 và byte 7 luôn bằng nhau trong mọi mẫu — cấu trúc đặt cùng một mã/giá
  trị cho cả HPF và LPF. Đây là quan hệ dữ liệu; MCU không có code nào ràng buộc hay
  kiểm tra sự bằng nhau này.

### 4.3 Encode

- Lưu trữ: 8 byte raw tại record 0x20; không có checksum/byte order transform ở đường
  USB/EEPROM/USART2.
- Encode verified ở MCU: **raw copy 1:1**. Encode trường (Hz, mã 1/3 hoặc 0x0100/0x0300)
  là **unverified (peer)**, do firmware DSP peer quyết định.

---

## 5. Đường đọc/ghi trong firmware MCU

### 5.1 Sơ đồ tổng quát

```
Main loop 0800C1EC
 ├─ USB frame dispatch 080097A4 (app_dispatch_completed_frame)
 │    ├─ A1 (0xA1): 0800A1A0 (app_a1_dispatch)
 │    │    └─ group 04: block <= 0xA, record <= 0x24 (0800A368–0800A370)
 │    │         └─ copy N byte từ frame+0xE -> B(block)+record*8
 │    │              (block*0x128: 0800A372–A376; base 0x20000DA6: 0800A3F6;
 │               copy loop: 0800A402–A410)  ← record 0x20 = offset 0x100
 │    │         └─ nếu record != 0x24 và N <= 8: gửi USART2 080098EC(4, block, record)
 │    │              (0800A46C); set dirty mask 0x20<<block (0800A416/A486)
 │    └─ A2 (0xA2): 0800802C (app_a2_dispatch)
 │         └─ group 04, selector 0x77: trả raw 0x128 byte của block
 │              (block*0x128: 080081E8–81F6; selector 0x77: 080081FC;
 │               copy loop 0800822A–0823A; response 08008320–08328)
 ├─ Panel UART1 foreground 0800AAA4 (app_auxiliary_commands)
 │    ├─ A1 TBB 0800B1CC: subs 1..0x23 — chỉ G0/G1/G2/preset/mode + r31+0xFA
 │    └─ A2 TBB 0800AE0A: chỉ đọc r31+0xFA / global / status
 │         → KHÔNG có sub nào chạm r32 (+0x100..+0x107)
 ├─ Push all parameter blocks 080089E0
 │    └─ 10 block × record 0..0x23 (gồm record 0x20) -> 080098EC, raw
 ├─ Startup probe 08008E94: chỉ gửi 04/0/0x1F (r31 block0), không đụng r32
 ├─ Preset/template + EEPROM 080073F8 (app_preset_block_io)
 │    ├─ param1=0: RAM -> EEPROM (block 0x128 byte hoặc record 8 byte)
 │    ├─ param1=1: EEPROM -> RAM
 │    ├─ param1=2: template flash -> EEPROM slot (factory init)
 │    └─ param1=3: template flash -> RAM
 └─ Factory default 08006BC4 (app_restore_settings)
      └─ gọi 080073F8(2, slot) cho slot 0..6, đặt mode=4 (08006C3C)
USART2 serializer 080098EC -> 08009A4C (USART2 DR)
    group 04: 0x20000DA6 + block*296 + record*8, đọc 8 byte raw, gửi nguyên
```

### 5.2 Bảng địa chỉ chính

| Chức năng | Hàm / địa chỉ | Chi tiết r32 | Tin cậy |
|---|---|---|---|
| USB A1 dispatch | `0800A1A0` (app_a1_dispatch) | `param_1`: 0 = ghi RAM hiện hành, 1..0x14 = ghi EEPROM theo `param_1*0x1120 + block*0x128 + 0x9A0`; `param_2=group`, `param_3=block`, `param_4=record`, `param_5=N`, `param_6=flag` | verified (static) |
| USB A1 group 04 bounds | `0800A368–0800A370` | `cmp r6,#0xa` (block), `cmp r7,#0x24` (record) → record `0x20` hợp lệ | verified (static) |
| USB A1 address + copy | `0800A372–A3FC`, `0800A402–A410` | `B = 0x20000DA6` (literal `0800A5F4`); offset `block*0x128 + record*8`; copy N byte từ frame `+0x0E`; với record 0x20 → `+0x100` | verified (static) |
| USB A1 hậu xử lý | `0800A412–A4A0` | record != 0x24; dirty `0x20<<block`; N<=8 → `080098EC(4,block,record)` tại `0800A46C`; bật cờ flush | verified (static) |
| USB A2 dispatch | `0800802C` (app_a2_dispatch) | group 04 selector `0x77`; raw block read | verified (static) |
| USB A2 group 04 read r32 | `080081E8–080081F6`, `0800822A–0823A` | base `0x20000DA6` (literal `08008450`); copy 0x128 byte từ `B(block)` ra response, không sửa byte | verified (static) |
| Panel UART1 | `0800AAA4` (app_auxiliary_commands), TBB A1 `0800B1CC`, A2 `0800AE0A` | Không có instruction nào dùng offset `0x100..0x107`; chỉ `+0xFA` (r31+2) tại `0800AC60–ACCC`, `0800AB58–AC32`, `0800B334–B360`, `0800B00A–B088`, `0800AD54–ADE6`. Không có ×10/÷10/clamp cho r32 | verified (static) |
| USART2 serializer | `080098EC` (app_build_5A_uart_frame) → `08009A4C` | `08009986–0800999A`: base `0x20000DA6` (literal `080099FC`) + block*296 + record*8; đọc 8 byte raw; `080099BA–080099CA` loop 8 byte; `08009A4C` ghi USART2 DR; không scale/mask/validate | verified (static) |
| Bulk 10×36 records | `080089E0` (app_push_output_parameter_blocks) | loop block 0..9, record 0..0x23 (gồm 0x20) → `080098EC`; raw | verified (static) |
| EEPROM flush/restore | `080073F8` (app_preset_block_io) | `080073F8–0800744E` tính slot base `slot*0x1120+0x400`; block0 tại `+0x5A0` (đủ 0x128 byte: `08007508–08007516`, hoặc record 8 byte `080074EA–08007506`); block1..9 `+0x6C8,+0x7F0,+0x918,+0xA40,+0xB68,+0xC90,+0xDB8,+0xEE0,+0x1008`; r32 nằm trong block +0x100 | verified (static) |
| Template pointers/init | `080073F8` param1=2; bảng `0800799C..C0` = `08008454..78` | 10 con trỏ `0x0800C58E + i*0x128`; copy 0x128 byte vào EEPROM/không diễn giải; `08006BC4` gọi `080073F8(2,slot)` cho slot 0..6 (08006C1C–08006C3A), mode default 4 (08006C3C) | verified (static) |
| No consumer | toàn listing `verified-run/evidence/listing.tsv` | Không có xref fixed-offset tới `B(i)+0x100..0x107` (i=0..9) trong code xử lý giá trị; chỉ copy/serialize/EEPROM. Các match số học `0x353/0x355/0x5A0/0x100` đều là EEPROM address/bitmap/NVIC/timer/bộ đệm khác | verified (static) |

### 5.3 Panel UART1 có chỉnh crossover không?

**Không.** Bảng TBB A1 tại `0800B1CC` (sub `0x00..0x23`) và A2 tại `0800AE0A` cho thấy:
- A1 sub `0x04`: `0800B334–B360` chỉ ghi `+0x59A` và `+0x6C2` = r31+2 của block 4/5
  (level/volume, ×10, không clamp).
- A1 sub `0x0B..0x12`: `0800AC60–ACCC` ghi r31+2 block `sub−0x0B` (0..7).
- A1 sub `0x13..0x22`: `0800AB58–AB92` ±1 clamp `0..600` trên r31+2.
- Các sub còn lại: `0x01` chọn preset, `0x02` mode, `0x03`/`0x07`/`0x08` global G1+8,
  `0x05`/`0x06` preset ±, `0x09`/`0x0A` mode ±, `0x23` global G2/settings — không sub
  nào đọc/ghi `B+0x100..0x107`.
- Các call `FUN_080098ec(4, ..., 0x1F)` trong panel chỉ gửi record `0x1F` (r31), không
  có record `0x20`.

---

## 6. Vì sao template khác mode 04 / mode 02? (ai đổi r32)

- **Không phải chuyển mode**: `A1 09 02` → `0800A0C0` chỉ đổi G0, ghi EEPROM 0x390,
  PB9 và gửi `09/0x...` qua USART2; không đụng Bank 04 (đã chứng minh trong
  `preset-analysis.md` §6.2). Firmware MCU cũng không có bảng ánh xạ mode → r32.
- Các đường duy nhất có thể thay r32 trong MCU:
  1. USB A1 group 04 record `0x20` (host/app ghi raw 8 byte) → `0800A1A0` copy →
     dirty/flush EEPROM.
  2. Chọn preset slot khác (`08007370` / `080073F8(1)`): nạp block `0x128` byte từ
     EEPROM slot, trong đó có r32.
  3. Factory default: `08006BC4` gọi `080073F8(2,slot)` ghi template flash vào EEPROM
     slot — chỉ khi EEPROM chưa khởi tạo (magic BA/BB/BC không có); sau đó preset trong
     EEPROM có thể đã bị app sửa.
- Do đó mode04 `(60,256,16000,256)` và mode02 `(20/60/1000, ..., 100/16000, ...)` là
  **preset đã chỉnh** so với template `(20,256,20000,256)`. Đường cụ thể host/app đã
  ghi r32 hay slot nào chứa nó **unverified (data-based)** — không có log USB/EEPROM
  slot dump trong các file local.

---

## 7. Các điểm "unverified (peer)" / giới hạn

- Ngữ nghĩa vật lý của 4 trường (`HPF/LPF`, Hz, slope/order/type, Q, enable) **không
  có trong firmware MCU**; chỉ suy từ dữ liệu → **unverified (peer)**.
- `0x0100`/`0x0300` (1/3) không có bảng tra/hằng số trong MCU; không thể khẳng định
  dB/oct, Butterworth/Linkwitz-Riley, order, hay Q=1.0/3.0.
- Không có consumer MCU kiểm tra/clamp/biến đổi tần số; mọi clamp/scale nếu có nằm ở
  peer DSP (**unverified (peer)**).
- Quan sát H9 mode 04 "sub 40–250 Hz" không khớp LPF 20000 Hz; H8 "sub" có r32 giống
  H7/full; cần dữ liệu/firmware peer hoặc đo thêm để kết luận (**unverified (peer)**).
- Bank 03 template có r32 `(20,0,20000,0)` nhưng layout Bank 03 khác Bank 04; không
  dùng chung kết luận.
- Báo cáo chỉ đọc file local; không ghi/không gửi lệnh USB/UART; các địa chỉ VA nêu
  trên có thể tái lập từ `verified-run/evidence/listing.tsv` + `decompiled/`.

---

## 8. Phụ lục: script offline đã chạy

Tất cả script chỉ đọc file local, không truy cập thiết bị:

- `r32_scan.py` — quét `listing.tsv` tìm mọi immediate offset ứng với r32 các block
  (`0x100+i*0x128+d`, i=0..9, d=0..7), displacement `#0x100..0x107`, và absolute RAM
  `0x20000DA6 + i*0x128 + 0x100..0x107`; phân loại false positive (EEPROM 0x353/0x355,
  bitmap 0x100, NVIC `0xE000E100`, ...). Kết quả: 0 access field-level tới r32.
- `r32_list.py` — truy vấn listing theo khoảng địa chỉ/prefix để trích instruction và
  xác nhận A1/A2/serializer/EEPROM/panel.
- `r32_dump.py` — SHA file; dump r32 3 nguồn + backup; kiểm export-01 == backup 10/10;
  giải mã bảng con trỏ template `0800799C..C0`/`08008454..78` và literal base
  `0x20000DA6`.
- `r32_compare.py` — thống kê tập giá trị từng field, kiểm `byte3==byte7` và
  `byte2==byte6==0`, diff mode02/mode04 vs template, dump r32 Bank03 template.
- `r32_manifest.py` — kiểm danh sách query trong backup manifest (chỉ có bank04 block,
  không có EEPROM slot dump).

---

## 9. Bổ sung sau quan sát thực tế (đính chính 2026-12-23)

Người dùng đính chính (mode 04, trạng thái sau `A1 09 02`):
- **H8 là full-range** (không phải sub).
- **H9 và H10 mới là sub**; H9 thấy **20 → 250 Hz**, H10 thấy **80 → 1000 Hz** (có thể cao hơn).

Đối chiếu `preset-mode4/bank-04.bin` (mode 04):

| Field | H8 (block 7) | H9 (block 8) | H10 (block 9) |
|---|---|---|---|
| r32 | `3c 00 00 01 80 3e 00 01` = (60, 256, 16000, 256) | `14 00 00 03 20 4e 00 03` = (20, 768, 20000, 768) | `3c 00 00 01 80 3e 00 01` = (60, 256, 16000, 256) |
| r33 | `64` × 8 (all lanes) | `64` × 8 (all lanes) | `00 00 00 00 00 64 00 00` (lane 5) |
| r34[0] | 4 | 6 | 5 |
| r35 last | `01` | `00` | `01` |
| r00–r30 | giống H7 | khác toàn bộ | giống H7 |

Diễn giải (cập nhật):
- **H9**: HPF `[0] = 20` khớp cận dưới quan sát 20 Hz; nhưng LPF `[2] = 20000` (20 kHz) không khớp cận trên ~250 Hz.
- **H10**: r32 giống hệt H8 `(60,256,16000,256)` → **r32 không phân biệt được H10 sub với H8 full-range**. Khác biệt H10 vs H8 chỉ ở r33 (lane 5 only vs all lanes) và r34[0] = 5 vs 4 (r31, r35, r00–r32 giống nhau).
- Cận trên thực tế (250 Hz ở H9, 1000 Hz ở H10) **không nằm trong r32 mode 04**: có thể do (a) loa vật lý gắn theo từng output, (b) peer DSP (r34[0] = 5/6 hoặc lane 5), (c) EQ/khác — **unverified (peer)**.
- Mode 02 trước đó: H9/H10 r32 = (20, 256, 100, 256) (~LPF 100 Hz) khớp vai trò sub; H8 = (60, 256, 16000, 256).
- Kết luận tĩnh `r32 = pass-through, không consumer` **không đổi**.
