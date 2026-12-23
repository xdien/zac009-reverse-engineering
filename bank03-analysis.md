# ZAC-009 (MLPH-EV1.03) — Phân tích đầy đủ Bank 03 (5 block × 288 byte)

Phạm vi: **chỉ phân tích tĩnh/offline**. Không gửi lệnh USB/UART, không ghi EEPROM,
không flash, không factory reset, không dùng app/mạng. Mọi kết luận dưới đây đọc từ file
local đã có trong workspace.

| Nguồn | Giá trị dùng trong báo cáo |
|---|---|
| `input/flash_64k.bin` | SHA-256 `97a5085c2266c5662e2079731440930fd150f8213fad218578b5ded06b4b2386` |
| `verified-run/evidence/listing.tsv` | SHA-256 `1deaab52a0a4216a66aa8f60d0e21c4063084e680429b2758cc53d6fd53a6819`; ưu tiên listing khi decompile lệch |
| `verified-run/evidence/decompiled/*.c`, `verified-run/function_map.csv` | đối chiếu pseudocode |
| `python-zac009/export-01/bank-03.bin` | runtime mode 02; 1440 byte; SHA-256 `52dbd4365b026555e3382c056240376d3aa319c7e46c1aa7c38caa4883570517`; **zero 1440/1440** |
| `python-zac009/export-01/manifest.json` | 5 block index 0..4, `actual_size=288`, `live_ram_address` 0x20000806..0x20000C86, tất cả `sha256=2d5565fb…` (zero) |
| `verified-run/evidence/app_init_ram.bin`, `boot_init_ram.bin` | vùng 0x20000806..0x20001088 và 0x20001936.. đều zero trong snapshot |
| `verified-run/evidence/scatter.json` | app scatter nạp 6992 byte tới 0x200002C0 (bao gồm vùng Bank 03) |

Quy ước độ tin cậy:

- **verified (static)**: thấy trực tiếp trong instruction/byte firmware.
- **unverified (data-based)**: suy từ dữ liệu template/export/EEPROM-quan-sát; chưa có
  consumer trong MCU chứng minh.
- **unverified (peer)**: muốn chốt phải có firmware/khai thác phía DSP peer; không có
  trong `flash_64k.bin`.

---

## 0. Kết luận ngắn

1. **Bank 03 = 5 block × 0x120 (288) byte = 1.440 byte**; RAM hiện hành (slot 0):
   `0x20000806 + block*0x120`, block `0..4` → `0x20000806..0x20000DA5`. Kết thúc đúng
   **`0x20000DA6` = Bank 04 block 0**. Không có byte đệm giữa 2 bank.
   **verified (static)** qua literal `0x08008438 → 0x20000806` và công thức `block*9*32`
   tại `08008082–08008090`; khớp manifest `live_ram_address`.
2. **Template flash của Bank 03 chỉ có 2 ảnh tĩnh**: block 0 dùng `0x0800D23E`
   (literal `0x0800843C`), block 1..4 **dùng chung** `0x0800D11E` (literal `0x08008440`).
   Khác Bank 04 (bảng 10 con trỏ riêng cho 10 block). Hai ảnh Bank 03 **chỉ khác 2 byte**
   `0xFE/0xFF` (r31+6/+7 = `C2 01` = 450 so với `58 02` = 600). **verified (static)**;
   ảnh mapping block 1..4 giống nhau là hệ quả trực tiếp của code fallback.
3. **36 record × 8 byte** (record `r00..r35`, offset `r*8`). `r00..r30` **giống hệt từng
   byte** template Bank 04: 31 band EQ ISO `(freq u16 LE, gain u16 LE=600, Q u16 LE=52,
   pad u16=0)`. `r31..r35` là dữ liệu riêng của Bank 03 (bảng §2). `r35` (offset 0x118)
   = `20 20 20 20 20 20 20 00` (7 space + NUL), tương đương record đệm/tên `r36` của
   Bank 04. **verified (static)** là byte; ngữ nghĩa EQ/tên là **unverified (data-based)**.
4. **Bank 03 chỉ có 2 consumer/writer trong MCU**: `0800802C` (`app_a2_dispatch`) và
   `0800A1A0` (`app_a1_dispatch`). Không có consumer field-level nào đọc giá trị Bank 03;
   không có panel UART1, không có `080073F8`/factory reset, không có boot push. Chỉ có 2
   literal trỏ base `0x20000806` (`08008438`, `0800A5C8`). **verified (static)**.
5. **Bank 03 KHÔNG được gửi ra USART2/DSP.** `080098EC` (`app_build_5A_uart_frame`)
   return ngay tại `080098FC–08009906` với group `1/2/3` trước mọi thao tác TX. Mọi lời gọi
   `080098EC(3,...)` từ A1/A2 handler đều là no-op. **verified (static)**.
6. **Vì sao runtime toàn zero**: RAM bị zero lúc init/boot; không có đường nào nạp template
   hay EEPROM Bank 03 vào live RAM lúc khởi động. A2 read selector `0x77`, slot 0 chỉ copy
   live RAM (đang zero) ra reply. Muốn có dữ liệu trong live RAM phải có lệnh ghi A1 group 03
   slot 0 hoặc A2 selector ≠ `0x77` (recall). Export-01 không tạo các lệnh đó.
   **verified (static) + data-based**; EEPROM thực tế không có dump nên không kiểm được.
7. **EEPROM path có tồn tại**: Bank 03 slot `s` block `b` tại
   `0x400 + s*0x1120 + b*0x120`; A1 group 03 slot 1..6 ghi 288 byte/block vào đây; A2 read
   slot 1..6 đọc EEPROM nếu slot “occupied”, nếu “empty” trả template. Factory reset
   `08006BC4` chỉ gọi `080073F8(2,slot)` khởi tạo Bank 04 (offset `+0x5A0`), **không khởi
   tạo vùng Bank 03 `+0x000..+0x59F`**. **verified (static)**.
8. **Có ít nhất 2 lỗi biên nghiêm trọng liên quan trực tiếp** (chỉ ghi nhận tĩnh, không thử):
   - **UART1 bug**: `block = sub − 0x0B` không kiểm tra `<10`; sub `0x15` → **block 10**
     → địa chỉ Bank 04 `0x20001936`, ghi `r31+2` tại `0x20001A30`; serializer group 04
     đọc 8 byte `0x20001A2E..0x20001A35` **ngoài Bank 04**. Các sub `0x17..0x22` →
     block `12..23`, càng vượt xa.
   - **USB group 03**: A1 cho phép block `0..5`; block 5 ghi thẳng vào **Bank 04 block 0**
     (`0x20000DA6`, EEPROM `0x9A0+slot*0x1120`). A2 group 03 không kiểm tra block nào
     (`byte8` 0..255) ở cả nhánh đọc `0x77` lẫn nhánh recall ⇒ đọc/ghi chéo vùng RAM khác.
     Ngoài ra A1 copy `N` byte không clamp còn 8 byte/record.
     **verified (static)**.
9. **Liên quan input EQ/input gain/surround/source processing**: firmware **không có bằng
   chứng** nào gắn Bank 03 với các khái niệm này (không chuỗi, không consumer, không gửi
   USART2). 5 block không gắn với số mode (0..5 = 6) hay bảng tra nào. Kết luận:
   **không xác minh được**; dữ liệu chỉ cho thấy cấu trúc giống EQ 31 band, có thể là bank
   cũ/không dùng. Chi tiết §7.
10. **r34/r35 delay & phase**: xem `r34-r35-delay-phase.md`. Tóm tắt: không có consumer,
    không có hằng số/chuỗi `48000/343/delay/phase`, panel UART1 không có sub delay/phase;
    Bank 03 template bổ sung một biến thể `[800, 56, 500, 0, 0]` tại 0x110 (chỉ là dữ liệu,
    unverified); dữ liệu mode04 mới (H1/H3 Left, H2/H4/H10 Right, H5–H8 both, H9 bass)
    khớp với `r33` lane parity + EQ của H9 (`r00..r30` band cao gain 480) — không chứng minh
    delay/phase; `dd`/`id` vẫn unverified.

---

## 1. Template Bank 03 trong flash

### 1.1 Bảng literal / con trỏ (verified static)

| Literal | Giá trị | Địa chỉ dùng | Ý nghĩa |
|---|---|---|---|
| `0x08008438` | `0x20000806` | `08008086`, `08008138`, `0800A5C8` | RAM base live Bank 03 |
| `0x0800843C` | `0x0800D23E` | `08008102`, `08008132` | Template Bank 03 block 0 |
| `0x08008440` | `0x0800D11E` | `08008104`, `08008134` | Template Bank 03 block 1..4 (dùng chung) |
| `0x08008450` | `0x20000DA6` | `080081F0` | RAM base Bank 04 (ngay sau Bank 03) |
| `0x08008454..78` | `0x0800C58E..CFF6` | `08008288..` | 10 template Bank 04 (đối chứng) |

Công thức index Bank 03 (`08008082–08008090`):
`r0 = block + (block << 3) = 9*block`; `r7 = 0x20000806 + (r0 << 5)` = `0x20000806 + block*0x120`.
Stride `0x120` = 288 byte = 36 record × 8 byte. **verified (static)**.

### 1.2 Năm block template

Do block 1..4 không có ảnh flash riêng, “dump 5 block” theo đúng fallback của firmware là:

| Block | Địa chỉ template | SHA-256 (288 byte) | Khác biệt |
|---:|---|---|---|
| 0 | `0x0800D23E` | `3b623b15bb039eb6…` | r31+6/+7 = `C2 01` (u16 450) |
| 1 | `0x0800D11E` | `8e4fafb2eab30c5b…` | r31+6/+7 = `58 02` (u16 600) |
| 2 | `0x0800D11E` | `8e4fafb2eab30c5b…` | giống hệt block 1 |
| 3 | `0x0800D11E` | `8e4fafb2eab30c5b…` | giống hệt block 1 |
| 4 | `0x0800D11E` | `8e4fafb2eab30c5b…` | giống hệt block 1 |

- Block 1..4 vs block 0: **chỉ 2 byte khác** tại offset `0xFE`,`0xFF`.
- Toàn bộ dump 16-byte/block + record map nằm trong `bank03-template-dump.txt`; ảnh nhị phân
  5 block dựng lại theo mapping code: `bank03-template-5blocks.bin` (1440 byte, SHA-256
  `f6009978110a09b50a91579413752ae1bff0bf81a087a1a81f8930ebd3475747`).
- Lưu ý: `0x0800D35E` trở đi **không phải** template Bank 03 (là code/data khác: `00 00 80 d3 …`,
  `ff…`). Không được lấy 5 block liền kề `D11E + i*0x120`. **verified (static)**.

### 1.3 Record map đầy đủ (36 × 8 byte)

Quy ước hex: block 0 = `D23E`; block 1..4 = `D11E` (D11E dùng cho cả 4 block).

| Rec | Off | Block 0 | Block 1..4 | u16 LE (block 0) | Ghi chú |
|---:|---:|---|---|---|---|
| r00 | 0x000 | `14 00 58 02 34 00 00 00` | giống b0 | 20, 600, 52, 0 | EQ band 0 (20 Hz) |
| r01 | 0x008 | `19 00 58 02 34 00 00 00` | giống b0 | 25, 600, 52, 0 | 25 Hz |
| r02 | 0x010 | `20 00 58 02 34 00 00 00` | giống b0 | 32, 600, 52, 0 | 32 Hz |
| r03 | 0x018 | `28 00 58 02 34 00 00 00` | giống b0 | 40, 600, 52, 0 | 40 Hz |
| r04 | 0x020 | `32 00 58 02 34 00 00 00` | giống b0 | 50, 600, 52, 0 | 50 Hz |
| r05 | 0x028 | `3f 00 58 02 34 00 00 00` | giống b0 | 63, 600, 52, 0 | 63 Hz |
| r06 | 0x030 | `50 00 58 02 34 00 00 00` | giống b0 | 80, 600, 52, 0 | 80 Hz |
| r07 | 0x038 | `64 00 58 02 34 00 00 00` | giống b0 | 100, 600, 52, 0 | 100 Hz |
| r08 | 0x040 | `7d 00 58 02 34 00 00 00` | giống b0 | 125, 600, 52, 0 | 125 Hz |
| r09 | 0x048 | `a0 00 58 02 34 00 00 00` | giống b0 | 160, 600, 52, 0 | 160 Hz |
| r10 | 0x050 | `c8 00 58 02 34 00 00 00` | giống b0 | 200, 600, 52, 0 | 200 Hz |
| r11 | 0x058 | `fa 00 58 02 34 00 00 00` | giống b0 | 250, 600, 52, 0 | 250 Hz |
| r12 | 0x060 | `3b 01 58 02 34 00 00 00` | giống b0 | 315, 600, 52, 0 | 315 Hz |
| r13 | 0x068 | `90 01 58 02 34 00 00 00` | giống b0 | 400, 600, 52, 0 | 400 Hz |
| r14 | 0x070 | `f4 01 58 02 34 00 00 00` | giống b0 | 500, 600, 52, 0 | 500 Hz |
| r15 | 0x078 | `76 02 58 02 34 00 00 00` | giống b0 | 630, 600, 52, 0 | 630 Hz |
| r16 | 0x080 | `20 03 58 02 34 00 00 00` | giống b0 | 800, 600, 52, 0 | 800 Hz |
| r17 | 0x088 | `e8 03 58 02 34 00 00 00` | giống b0 | 1000, 600, 52, 0 | 1 kHz |
| r18 | 0x090 | `e2 04 58 02 34 00 00 00` | giống b0 | 1250, 600, 52, 0 | 1.25 kHz |
| r19 | 0x098 | `40 06 58 02 34 00 00 00` | giống b0 | 1600, 600, 52, 0 | 1.6 kHz |
| r20 | 0x0A0 | `d0 07 58 02 34 00 00 00` | giống b0 | 2000, 600, 52, 0 | 2 kHz |
| r21 | 0x0A8 | `c4 09 58 02 34 00 00 00` | giống b0 | 2500, 600, 52, 0 | 2.5 kHz |
| r22 | 0x0B0 | `4e 0c 58 02 34 00 00 00` | giống b0 | 3150, 600, 52, 0 | 3.15 kHz |
| r23 | 0x0B8 | `a0 0f 58 02 34 00 00 00` | giống b0 | 4000, 600, 52, 0 | 4 kHz |
| r24 | 0x0C0 | `88 13 58 02 34 00 00 00` | giống b0 | 5000, 600, 52, 0 | 5 kHz |
| r25 | 0x0C8 | `9c 18 58 02 34 00 00 00` | giống b0 | 6300, 600, 52, 0 | 6.3 kHz |
| r26 | 0x0D0 | `40 1f 58 02 34 00 00 00` | giống b0 | 8000, 600, 52, 0 | 8 kHz |
| r27 | 0x0D8 | `10 27 58 02 34 00 00 00` | giống b0 | 10000, 600, 52, 0 | 10 kHz |
| r28 | 0x0E0 | `d4 30 58 02 34 00 00 00` | giống b0 | 12500, 600, 52, 0 | 12.5 kHz |
| r29 | 0x0E8 | `80 3e 58 02 34 00 00 00` | giống b0 | 16000, 600, 52, 0 | 16 kHz |
| r30 | 0x0F0 | `20 4e 58 02 34 00 00 00` | giống b0 | 20000, 600, 52, 0 | 20 kHz |
| **r31** | 0x0F8 | `00 00 01 01 00 00 c2 01` | `00 00 01 01 00 00 58 02` | 0, 257, 0, 450 / 600 | **Bank 03-specific** |
| **r32** | 0x100 | `14 00 00 00 20 4e 00 00` | giống b0 | 20, 0, 20000, 0 | 2 cặp freq/code, code=0 |
| **r33** | 0x108 | `00 00 00 00 00 00 00 00` | giống b0 | 0, 0, 0, 0 | 8 byte zero |
| **r34** | 0x110 | `20 03 38 00 f4 01 00 00` | giống b0 | 800, 56, 500, 0 | (2 byte cuối `00 00`) |
| **r35** | 0x118 | `20 20 20 20 20 20 20 00` | giống b0 | 7×0x20 + NUL | giống pad/name r36 Bank 04 |

Ghi chú: `r00..r30` của Bank 03 **trùng từng byte** `r00..r30` template Bank 04
(`0x0800C58E`). `r32` của Bank 03 có cùng cặp giá trị `20` / `20000` nhưng 2 byte code là
`0` thay vì `1` của Bank 04. `r35` của Bank 03 trùng `r36` (0x120) của Bank 04.

---

## 2. Layout / endianness / miền giá trị quan sát

Không có data runtime khác (EEPROM không được dump trong các file local; capture backup là
USB, không phải EEPROM); do đó miền giá trị chỉ từ template (2 ảnh) + runtime zero. Không
được tự bịa thêm mẫu.

### 2.1 Endianness

Các giá trị khớp rõ ràng khi đọc **u16 little-endian** (dữ liệu-based):
- `14 00` → 0x0014 = 20; `20 4e` → 0x4e20 = 20000; `58 02` → 0x0258 = 600; `34 00` → 52.
- `20 03` → 0x0320 = 800; `f4 01` → 0x01F4 = 500; `38 00` → 0x0038 = 56; `c2 01` → 450.
- Firmware MCU **không đọc từng field** (chỉ raw copy 8 byte) ⇒ endianness/field type là
  **unverified (data-based)**; byte order thô là **verified (static)**.

### 2.2 Layout từng record / miền giá trị (observed template)

| Record | Đề xuất đọc | Giá trị quan sát (2 ảnh template) | Range template | Ghi chú |
|---|---|---|---|---|
| r00..r30 | `[u16 freq][u16 gain][u16 Q][u16 pad]` LE | freq = dãy ISO 20..20000; gain = 600; Q = 52; pad = 0 | freq {20..20000}, gain {600}, Q {52}, pad {0} | Giống hệt Bank 04 template; **data-based** EQ |
| r31 | `[u16 0][u16 0x0101][u16 0][u16 600/450]` (hoặc `u8 0,0,1,1,0,0` + u16 cuối) | block0 `0, 257, 0, 450`; block1..4 `0, 257, 0, 600` | u16 {0,257,0,450/600} | Không giống layout r31 Bank 04 (`1,600,0,0x0600`). Không consumer |
| r32 | `[u16 20][u8 0][u8 0][u16 20000][u8 0][u8 0]` | `20, 0, 20000, 0` | `{20}`, `{0}`, `{20000}`, `{0}` | Cùng “shape” r32 Bank04 (20,×,20000,×) nhưng code byte 3/7 = 0 (Bank04 = 1). **data-based** |
| r33 | 8 byte thô | tất cả `00` | {0} | Bank04 r33 template có lane0=100; Bank03 zero |
| r34 | `[u16 800][u16 56][u16 500][u8 0][u8 0]` | 800, 56, 500, 0, 0 | {800},{56},{500},{0},{0} | Trùng 2 hằng 56/500 của Bank04 r34/r35; khác u16 đầu (800 vs id 1..6 / 420) |
| r35 | 8 byte | `20 20 20 20 20 20 20 00` | 7×0x20 + NUL | Dạng tên/đệm; trùng Bank04 r36 (0x120) |

### 2.3 Số record thực / record đệm

- Block = 288 = 36 record (0..0x23) nếu chia 8. Nhưng **record 0x23 là record đệm**:
  - A1 group 03 chặn `record > 0x23` (`0800A20E–0800A210`), và **đặc biệt bỏ qua
    serialize khi `record == 0x23`** (`0800A2BA–0800A2BC` nhảy tới ACK `0800A244`).
  - Bulk loop của Bank 03 gửi `0..0x22` (**35 record**) (`0800A2E8–0800A304`, `cmp r4,#0x23`).
  - Record 0x23 trong template là 7 space + NUL.
  ⇒ **35 record tham số + 1 record kết thúc/đệm**. Bank 04 tương tự: `record 0x24` là đệm,
  bulk loop 0..0x23 (36 record tham số). **verified (static) cho cơ chế skip/loop;
  unverified (data-based) cho tên “pad/name”.**

---

## 3. So sánh cấu trúc Bank 03 vs Bank 04

| Thuộc tính | Bank 03 | Bank 04 | Nguồn / tin cậy |
|---|---|---|---|
| Kích thước block | 0x120 = 288 byte | 0x128 = 296 byte | literal/loop verified static |
| Số block | 5 (0..4) | 10 (0..9) | RAM layout + manifest verified |
| Tổng | 1440 byte | 2960 byte | verified |
| RAM base slot 0 | 0x20000806 | 0x20000DA6 = Bank03 + 5*0x120 | verified static |
| Số record | 36 (0..0x23), 0x23 = đệm; 35 tham số | 37 (0..0x24), 0x24 = đệm; 36 tham số | code bound + data |
| Template | 2 ảnh: block0 `0x0800D23E`; block1..4 `0x0800D11E` (chung) | 10 ảnh riêng `0x0800C58E + i*0x128` | literal table verified |
| `r00..r30` | 31 band EQ ISO, giống hệt B04 template | 31 band EQ ISO | byte compare verified |
| `r31` | `00 00 01 01 00 00 58 02` (b0: `c2 01`) | `01 00 58 02 00 00 00 06` (template) | khác layout/giá trị |
| `r32` | `20, 0, 20000, 0` (code 0/0) | template `20, 256, 20000, 256`; mode02/04 đã chỉnh | khác flag |
| `r33` | zero 8 byte | template `64 00…`; mode04 lane 100 | khác |
| `r34` | 800, 56, 500, 0, 0 | id 1..6, 56, 500, 1, 0 (mode02/04) | khác u16 đầu & flags |
| `r35` | 7 space + NUL (đệm) | `420, 56, 500, 0, dd` (A) hoặc form B | Bank03 thiếu record này |
| `r36` | không có | 7 space + NUL (đệm) | B03 r35 ↔ B04 r36 |
| EEPROM slot s | `0x400 + s*0x1120 + b*0x120` | `0x9A0 + s*0x1120 + i*0x128` (tương đương `+0x5A0` trong slot base) | verified static |
| Khởi tạo factory | Không có (080073F8 chỉ ghi offset +0x5A0..) | `080073F8(2,slot)` ghi 10 block template | verified static |
| USB A1 bounds | block ≤ 5 (lỗi: nhận 5); record ≤ 0x23 | block ≤ 0xA (lỗi: nhận 0xA); record ≤ 0x24 | verified static |
| A2 read bounds | block **không kiểm**; slot 0..6 | block **không kiểm**; slot 0..6 | verified static |
| USART2 serializer | **bị loại** (`group 3` return) | gửi raw group 4 | verified static |
| Consumer field | Không | Không (chỉ hành vi DSP peer ngoài MCU) | verified static |
| Panel UART1 | Không truy cập Bank03 | Chỉ r31+2 (volume) | verified static |

Kết luận so sánh: Bank 03 trông như **biến thể thu gọn/cũ** của cùng khuôn preset: cùng
EQ 31 band, cùng hằng 56/500 ở 0x114/0x116, cùng record đệm tên, nhưng thiếu record
`0x118` kiểu `420/56/500`, khác layout r31/r32 flags, và đặc biệt **không được nối vào
serializer/DSP**. Đây là quan sát cấu trúc; không suy ngữ nghĩa.

---

## 4. Firmware xrefs: consumer / reader / writer

### 4.1 Đường A2 — `0800802C` (`app_a2_dispatch`)

Frame A2 (theo `080097A4`): byte 6 = slot (`r0`), byte 7 = group (`r1`), byte 8 =
block/index (`r2`), byte 9 = selector (`r3`), length u16 tại byte 12–13. Handler chuẩn hóa
slot `>6 → 0` (`08008034–08008038`).

| VA | Hành vi | Tin cậy |
|---|---|---|
| `0800802C` | Dispatch A2/A1 chung (group 3/4/9...) | verified |
| `08008082–08008090` | `r7 = 0x20000806 + block*0x120`; `r10=0x120` | verified |
| `08008092–08008094` | `cmp r3,#0x77; beq read` — selector 0x77 = read; ≠0x77 = nhánh side-effect | verified |
| `080080C0–080080D2` | **slot=0, selector 0x77**: copy 288 byte từ live RAM `[r7]` vào response (`0x20000592 + 0xe = 0x200005A0`), đặt length `0x120` | verified |
| `080080D6–080080FE` | slot 1..6: nếu `FUN_08007C34(slot) != 0` (slot occupied) → `FUN_08006A10(slot*0x1120 + block*0x120 + 0x400, buf, 0x120)` đọc EEPROM vào response | verified |
| `08008100–0800811A` | slot 1..6 empty: copy template `0x0800D11E`, nếu `block==0` ghi đè `0x0800D23E`; length `0x120` | verified |
| `08008124–0800812C` | set type `0x53`, gọi `0800982C` (response builder) | verified |
| `08008096–080080BE` | selector ≠ 0x77, slot 1..6 occupied: đọc EEPROM slot vào **live RAM** `[r7]` | verified |
| `08008130–0800815A` | selector ≠ 0x77, slot 1..6 empty: copy template → **live RAM** (block0 D23E, khác D11E) | verified |
| `08008164–08008176` | selector ≠ 0x77, slot≠0: ghi live RAM → EEPROM **`0x400 + block*0x120`** (vùng working slot 0, không cộng slot) | verified |
| `0800817A–0800818A` | cập nhật byte current-slot `0x2000022F` + EEPROM offset 0x10 | verified |
| `0800818E–080081D8` | copy live RAM → response; nếu `block == *0x200019D8` gọi loop `080098EC(3, block, 0..)` (no-op do group3 bị loại) | verified |

A2 read `0x77` **không ghi RAM/EEPROM**; nhánh selector ≠ `0x77` mới có side-effect ghi
live RAM/EEPROM (đây là đường recall/template nạp RAM). **Không có kiểm tra `block`** trong
bất kỳ nhánh nào của group 03 — `block = byte8` 0..255. **verified (static)**.

### 4.2 Đường A1 — `0800A1A0` (`app_a1_dispatch`)

Frame A1: `r0`=slot (byte6), `r1`=group (byte7), `r2`=block (byte8), `r3`=record (byte9),
`param_5`=N (length từ frame[12:14]), `param_6`=byte10.

| VA | Hành vi | Tin cậy |
|---|---|---|
| `0800A1A0–0800A1AE` | entry; slot >6 → 0 | verified |
| `0800A20A–0800A210` | group 03: **`cmp r6,#5; bhi reject`** (block 0..5), `cmp r7,#0x23; bhi reject` (record 0..35) | verified |
| `0800A212` | `local_28 = block*9` (dùng `*0x20` sau) | verified |
| `0800A21C–0800A23A` | **slot 1..6**: `FUN_08006B48(0x400 + slot*0x1120 + block*0x120, 0x20000400, 0x120)` — ghi **toàn bộ 288 byte** từ frame buffer vào EEPROM (bỏ qua record/N) | verified |
| `0800A29C` | literal `0x0800A5C8 → 0x20000806` | verified |
| `0800A29E–0800A2B8` | **slot 0**: source `0x20000806 + block*0x120 + record*8`; copy `N` byte từ `0x20000400+0xe` vào live RAM | verified |
| `0800A2BA–0800A2BC` | nếu `record == 0x23` → nhảy ACK `0800A244` (không serialize/dirty) | verified |
| `0800A2C6–0800A2C8` | nếu `N <= 8` → single record path `0800A324` (`080098EC(3,block,record)`) | verified |
| `0800A2CC–0800A304` | nếu `N >= 9`: set cờ; nếu global `0x200019D8 == block` → loop `record 0..0x22` (35) gọi `080098EC(3,...)` | verified (các lời gọi là no-op) |
| `0800A244–0800A24E` | ACK type `0x51`, len 0, `0800982C` | verified |
| `0800A1D2`/`0800A1D8` | group 4/9 khác (không chạm Bank03) | verified |

Hệ quả A1 group 03:
- slot 0: ghi vào live RAM Bank 03. **`block` được phép tới 5** → block 5 ghi vào
  `0x20000DA6` = **Bank 04 block 0**; `N` không bị clamp `<=8` hay `<=288`, nên có thể
  tràn nhiều record/block kế tiếp. **verified (static)**.
- slot 1..6: ghi EEPROM `0x400 + slot*0x1120 + block*0x120`; block 5 → `0x9A0 + slot*0x1120`
  = **Bank 04 slot EEPROM block 0**, ghi 288 byte (đè Bank04 r00..r35). **verified (static)**.
- mọi gọi serialize group 3 đều là no-op (§4.3).

### 4.3 USART2 — `080098EC` (`app_build_5A_uart_frame`)

- `080098FC–08009906`:
  - `cmp r4,#1; beq 080099EC` (return)
  - `cmp r4,#2; beq 080099EC`
  - **`cmp r4,#3; beq 080099EC`**
  ⇒ group 1/2/**3** return ngay, không viết `0x5A/0xEE/0x51`, không gọi `08009A4C`
  (USART2 writer, base `0x40004400` tại `0x08009A6C`). **verified (static)**.
- group 4 (`08009986–08009998`): `r0 = 0x20000DA6 + block*37*8 + record*8` (37*8 = 0x128),
  đọc 8 byte raw; group 9... đi nhánh khác. Vì vậy chỉ Bank 04 (và các nhóm không phải
  1..3) mới ra USART2. **verified (static)**.
- Callers vào `080098EC(3,...)`: `0800802C` (`080081BA`), `0800A1A0` (`0800A2F4`,
  `0800A32C`), `080089E0` (bulk, chỉ group 4/9), `08008CC4` probe (group 4), ... Tất cả
  lời gọi group 3 đều bị chặn trong `080098EC`. **verified (static)**.

### 4.4 EEPROM / preset / factory reset

- `08006A10` đọc EEPROM (wrapper gọi `080069A0` I2C), `08006B48` ghi EEPROM theo trang
  (paged write); `0800614E` delay busyloop; `08007C34` kiểm “slot occupied” bằng 15 byte tên
  (`DAT_08007C54 + slot*0x10`, ký tự printable).
- **`080073F8` (`app_preset_block_io`)**: chỉ thao tác Bank 04 — base `slot*0x1120+0x400`,
  các block tại `+0x5A0, +0x6C8, ... +0x1008` (10 block × 0x128). Không có offset nào
  `+0x000..+0x59F` (Bank 03). **verified (static)**.
- **`08006BC4` (`app_restore_settings`)** factory default: kiểm magic EEPROM 1/2/3 (`BA/BB/BC`),
  ghi name/EEPROM 0x80/0x90/0x390, gọi `080073F8(2, slot)` cho slot 0..6, set mode 4
  (`0x200019D8=4`), … **không gọi Bank 03**. **verified (static)**.
- Không có magic/phiên bản/khởi tạo riêng cho Bank 03 EEPROM. **verified (static)** cho
  việc không có code khởi tạo; nội dung EEPROM thực tế **unverified** (không có dump local).

### 4.5 Panel UART1 — `0800AAA4` (`app_auxiliary_commands`) và bug `sub − 0x0B`

- Không có literal nào trỏ tới `0x20000806` trong panel/UART1; quét toàn bộ listing chỉ có
  2 literal base ở A1/A2. Panel chỉ chạm Bank 04 `r31+2` (`+0xFA`), không chạm Bank 03.
  **verified (static)**.
- **Bug (static)**: nhánh UART1 sub command `0x0B..0x12` (`0800AC60–0800ACCC`) và `0x13..0x22`
  (`0800AB58–0800AB92`, tăng/giảm ±1, clamp 0..600) đều tính:
  `block = sub - 0x0B`, rồi địa chỉ `0x20000DA6 + block*0x128 (+ 0xFA cho r31+2)`
  (`0800AB5E`/`0800AB68`, `0800AC66`). Không có kiểm tra `block < 10`.
  - `sub = 0x15` ⇒ `block = 0x0A = 10` ⇒ base `0x20001936` (đúng bằng **hết Bank 04**,
    nơi bắt đầu buffer toàn cục `0x20001936`); thao tác đọc/ghi `u16` tại
    `0x20001936 + 0xFA = 0x20001A30` (ghi khi `uVar14 < 600`, tức tăng; nhánh 0x15 là
    `bVar2=true`).
  - Sau đó gọi `FUN_080098EC(4, block=10, record=0x1F, ...)`: nhánh group 4 tính
    `0x20000DA6 + 10*0x128 + 0x1F*8 = 0x20001A2E`, đọc 8 byte tới `0x20001A35` và gửi
    USART2 frame group 04 block 10 record 31 (block không tồn tại trong mô hình 0..9).
  - `0x20001936..0x20001944` là buffer tên 15 byte (dùng ở `0800802C`/`0800A1A0`, EEPROM
    0x80); `0x20001A30` nằm ngoài buffer này, không thấy literal trực tiếp nào tham chiếu
    trong listing ⇒ rơi vào **vùng RAM toàn cục khác chưa định danh**, chắc chắn **ngoài
    Bank 04**.
  - Các sub `0x17..0x22` ⇒ block `0x0C..0x17` (12..23) ⇒ `0x20000DA6+block*0x128` lên tới
    `0x2000283E` (sub 0x22), ngoài vùng RAM 20 KB (0x20000000..0x20005000 vẫn trong RAM
    nhưng ngoài Bank 04) — không kiểm tra gì.
  - **Chỉ phân tích tĩnh; không thử/không gửi lệnh.**

---

## 5. USB commands / EEPROM / đường truyền tới DSP (bảng tổng hợp)

### 5.1 Lệnh đọc USB (A2 group 03 selector `0x77`)

Frame:`77 77 77 EE | A2 | addr | slot | 03 | block | 77 | ... | len=0 ... XOR AA`
(byte6=slot, byte7=group=03, byte8=block, byte9=selector=0x77; đối chiếu `080097DC–0800980E`).

| slot | Kết quả | Nguồn dữ liệu | Ghi chú |
|---:|---|---|---|
| 0 | 288 byte block `block` | live RAM `0x20000806 + block*0x120` | runtime export-01: **toàn zero** |
| 1..6, slot empty (`08007C34==0`) | 288 byte template | block 0: `0x0800D23E`; block 1..4: `0x0800D11E` | không ghi RAM |
| 1..6, slot occupied | 288 byte EEPROM | `0x400 + slot*0x1120 + block*0x120` | EEPROM chưa dump |

Response: type `53`, N=0x120 (288) → 304 byte frame (4 report đầy + report 48 byte frame + 16
zero), XOR/AA như chuẩn. **verified (static)**; live export khớp zero.

### 5.2 Lệnh ghi USB (A1 group 03)

Frame A1 với byte6=slot, byte7=03, byte8=block, byte9=record, byte10=extra, len=N,
payload `N` byte sau header.

| slot | Hành vi | Địa chỉ | Điều kiện/ghi chú |
|---:|---|---|---|
| 0 | copy `N` byte payload vào live RAM | `0x20000806 + block*0x120 + record*8` | block 0..5 (lỗi, 5 = Bank04), record 0..0x23, `N` không clamp; record=0x23 skip serialize |
| 1..6 | ghi **toàn bộ 288 byte** (từ `0x20000400`) vào EEPROM | `0x400 + slot*0x1120 + block*0x120` | block 0..5 (lỗi); bỏ qua record/N; delay 5 (`0800614E`) rồi ACK |
| mọi slot | sau khi ghi: serialize group 3 (nếu record≠0x23) | `080098EC` → **return ngay** | không ra USART2 |

### 5.3 EEPROM offsets

- Bank 03: `B3_EEPROM(slot, block) = 0x400 + slot*0x1120 + block*0x120`, slot 0..6,
  block 0..4. (slot 0: 0x400..0x99F; slot 1: 0x1520..0x1ABF; ...).
- Bank 04: `B4_EEPROM(slot, block) = 0x9A0 + slot*0x1120 + block*0x128`
  = `0x400 + slot*0x1120 + 0x5A0 + block*0x128`.
- **Chồng lấn có chủ đích/không kiểm**: Bank03 `block=5` tính ra `0x9A0+slot*0x1120` = Bank04
  block 0 slot EEPROM (đúng bằng `0x400+slot*0x1120+5*0x120`).
- Không có magic/CRC cho Bank 03; không có code khởi tạo EEPROM Bank 03 trong factory
  reset. **verified (static)**; EEPROM thực tế **unverified** (không có file dump).

### 5.4 Đường tới DSP

- Chỉ có USART2 `0x40004400` qua `080098EC → 08009A4C`; group 1/2/3 bị return ở đầu hàm;
  group 4 đọc raw Bank04.
- Không có đường nào khác (I2C, SPI, DMA) đọc Bank03: literal base chỉ 2 chỗ ở A1/A2.
- **Kết luận**: Bank 03 **không có đường truyền tới DSP** trong firmware MCU hiện có.
  **verified (static)**.

---

## 6. Vì sao runtime `export-01/bank-03.bin` toàn zero

Dữ kiện: 1440/1440 byte zero; 5 block SHA giống nhau `2d5565fb…`; init RAM snapshot
(`app_init_ram.bin`, `boot_init_ram.bin`) zero tại 0x20000806..0x20001088; manifest ghi
live_ram_address đúng 0x20000806.

| Giả thuyết | Bằng chứng | Kết luận |
|---|---|---|
| (1) RAM zero lúc init/boot; **không có code nạp template/EEPROM vào live RAM khi boot** | Chỉ 2 literal base ở handler USB; không có instruction nào ở boot/main trỏ template Bank03 (`0x0800D23E/D11E`) hay base Bank03; scatter/init snapshot zero; `080073F8` chỉ Bank04; `08006BC4` chỉ gọi 080073F8 | **verified (static) + data-based (mạnh)** — nguyên nhân chính |
| (2) A2 read slot 0 chỉ copy live RAM, **không** tự nạp template | `080080C0–080080D2`: `ldrb [r7,r0] → response`; template chỉ dùng ở nhánh slot 1..6 empty `08008100–0800811A` | **verified (static)** — chứng minh trực tiếp vì sao reply zero |
| (3) Không có EEPROM backing / bị bỏ qua | Có EEPROM backing (`0x400+slot*0x1120+...`) ở A1/A2; nhưng không có init factory và không có lệnh A1 nào trong export-01; EEPROM chưa dump | Backing tồn tại: verified; nội dung EEPROM: **unverified** |
| (4) Bị memset/zero hoá | Không tìm thấy instruction ghi zero riêng vào vùng này; boot/init đã zero cả vùng (snapshot). Không có `memset` gọi Bank03 | **verified (static): không có writer nào khác**; zero từ init |
| (5) Chỉ ghi khi có source/mode nhất định | Không có consumer/điều kiện mode nào gắn Bank03; handler không kiểm mode/source | **không có bằng chứng** (bác bỏ giả thuyết như cơ chế zero) |
| (6) Serializer/USART2 bỏ qua | Đúng: group3 return sớm `080098FC–08009906` | **verified (static)** — nhưng đây là lý do Bank03 không tới DSP, **không** phải lý do RAM zero |
| (7) Bug copy size/địa chỉ | Có bug biên block/N (A1/A2/UART1), nhưng trong export-01 block 0..4 slot 0, dữ liệu copy đúng 0x120 từ vùng zero → không phải bug gây zero | **verified**: bug tồn tại nhưng không giải thích zero |

**Diễn giải cuối**: sau boot, vùng 0x20000806 (nằm trong vùng scatter/BSS 0x200002C0..)
zero. Không có đường nạp Bank03 lúc init. Export-01 chỉ gửi A2 `03/77` slot 0 block 0..4 →
handler copy live RAM zero → export zero. Nếu query cùng block với **slot 1..6** (slot empty)
thì handler sẽ trả template `D23E/D11E` (khác zero); đây là dự đoán tĩnh có thể kiểm chứng
sau (không thực hiện ở đây). Muốn live RAM có dữ liệu cần A1 group 03 slot 0 (hoặc A2
selector ≠0x77 recall slot) — chưa có capture nào như vậy.

---

## 7. Bank 03 có liên quan input EQ / input gain / surround / source processing không?

Những gì **verified (static)**:

- Không có chuỗi nào trong firmware gợi `input`, `source`, `surround`, `EQ`, `gain`,
  `delay`, `phase` (đã quét printable strings trong `flash_64k.bin`; không hit chuỗi nào
  chứa các từ này).
- Không có consumer/đọc field nào của Bank 03 ngoài copy raw; không có bảng tra index →
  input/output; không có tham chiếu tới 5 block từ mode (mode 0..5 là 6 giá trị, không khớp 5).
- Bank 03 không được gửi qua USART2 tới DSP (group 3 bị loại); không có consumer nội bộ
  nào khác. Vì vậy **không thể** nối Bank 03 với input EQ, input gain, surround hay source
  processing bằng bằng chứng firmware.

Những gì **unverified (data-based)**:

- `r00..r30` giống hệt EQ 31 band của Bank 04 → template Bank 03 **có dạng EQ** (giả định
  EQ/data-based). Nhưng `r31` khác layout, `r32` code=0, `r33` zero, `r34` 800/56/500, `r35`
  đệm; không có gì chứng minh nó là “input EQ” hay “output EQ”.
- 5 block có thể là 5 nguồn input, 5 kênh, hoặc chỉ là bank cũ 5 block; **không có bằng
  chứng** trong flash. Nếu muốn kiểm chứng phía peer: cần firmware DSP hoặc đo bus
  USART2 xem có frame group 03 không (theo code MCU thì không).
- Khả năng “dead/legacy bank” phù hợp với mọi dữ kiện (không init, không gửi DSP, không
  consumer, chỉ còn đường USB/EEPROM). **unverified (peer)** nhưng là giả thuyết gọn nhất.

---

## 8. Cập nhật r34/r35 — delay & phase (tóm tắt; chi tiết ở `r34-r35-delay-phase.md`)

- **Không có delay/phase trong firmware MCU**: r34/r35 chỉ là record opaque, copy raw
  USB/EEPROM/template/USART2; không có instruction đọc/so/clamp/scale; không có hằng
  `0x1A4`/`0x38`/`0x1F4` gắn với record; không có `48000`, `343`, `phase`, `delay`; panel
  UART1 không có sub delay/phase (chỉ volume `r31+2`). Bank 03 cũng không có consumer.
- **Bank 03 template bổ sung dữ kiện mới**: record 0x110 của Bank 03 =
  `20 03 38 00 f4 01 00 00` = **`[800, 56, 500, 0, 0]`** (cả 5 block; khác block0/1..4
  không đổi). So với Bank 04 r34 `[id 1..6, 56, 500, 1, 0]` và r35 `[420, 56, 500, 0, dd]`.
  56/500 là hằng xuất hiện ở cả 2 bank; `800` là giá trị thứ ba (cạnh `420`/id) — **chỉ dữ
  liệu, unverified**; không có consumer để gọi là delay hay phase.
- **Không có trường phase được chứng minh**. Ứng viên `dd` (r35 byte7) vẫn chỉ tương quan
  preset/mode (mode02: 0 toàn bộ; mode04: 1 trừ H9; template: 0) và **không** phân biệt
  Left/Right/Both ở quan sát mode04. `r34 id` cũng không phải polarity/phase.
- **Liên hệ quan sát mode04 mới**:
  - H1/H3 Left, H2/H4/H10 Right: trong mode04 `r33` các block này chỉ 1 lane `100`:
    H1 lane0, H2 lane1, H3 lane2, H4 lane3, H10 lane5. Quan sát khớp **lane chẵn → Left,
    lane lẻ → Right** trong snapshot này (5/5 block single-lane). **unverified (data-based)**;
    `r31/r34/r35` không phân biệt L/R.
  - H5–H8 both: `r33` all-lane `100` (cùng H9); H5–H8 `r34 id` 1..4, `dd=1`.
  - H9 both (bass): `r33` all-lane; `r34 id=6`, `dd=0` (khác mọi block khác); `r32 =
    (20, 768, 20000, 768)`; đặc biệt **EQ r00–r30 của H9 có band 9..30 (≥160 Hz) hầu hết
    gain 480 (band 9=160 Hz và band 11..30; riêng band 10=200 Hz gain 510)**
    (nếu 600 = 0 dB, 480 = −12 dB) trong khi các band thấp giữ 480..621 → phù hợp quan sát
    bass-only. Đây là **data-based**, không phải delay/phase; LPF 20000 không giải thích
    cận trên 250 Hz.
  - H10 Right: `r33` lane5; `r34 id=5`; `dd=1`; không có trường delay/phase.
- Kết luận: không có bằng chứng mới cho delay/phase trong MCU; `r34/r35` vẫn là các record
  pass-through, ngữ nghĩa **unverified (peer)**. Chi tiết bảng + phép tính 48k/44.1k/cm/0.1ms
  ở `r34-r35-delay-phase.md`.

---

## 9. Giới hạn / việc chưa xác minh

1. Không có EEPROM dump local ⇒ nội dung Bank 03 EEPROM (slot 0..6) **unverified**; mọi
   phát biểu về EEPROM chỉ là hành vi code.
2. Không có firmware peer DSP ⇒ ngữ nghĩa EQ/field/record 0x110/0x118 và việc DSP có bao
   giờ nhận group 03 bằng đường khác hay không là **unverified (peer)**. Theo MCU hiện có:
   không có đường gửi.
3. Các bug biên (A1/A2 block 5+, UART1 sub 0x15→block 10, N không clamp) chỉ được xác minh
   tĩnh từ listing; **không gửi lệnh, không thử**.
4. Không xác định được 0x20001A30 thuộc biến nào (không có literal trực tiếp); chỉ chắc
   chắn nằm ngoài 10 block Bank04 (0x20000DA6..0x20001936).
5. Việc Bank 03 là “input EQ”/“surround”/“source processing” hay bank chết: **không có
   bằng chứng**; giả thuyết cần peer/bench.

---

## 10. Script / artifact offline

| File | Nội dung |
|---|---|
| `b3_final_data.py` | dựng `bank03-template-5blocks.bin`, `bank03-template-dump.txt`; kiểm diff template, runtime zero, công thức địa chỉ, UART1 block=10 |
| `b3_dump.py` | dump/parse 36 record Bank03 vs Bank04; bảng giá trị mode02/mode04 r31..r36 |
| `b3_explore.py`, `b3_lits2.py` | tìm literal/pointer 0x20000806, template ptr, base Bank04; in literal UART1 |
| `b3_tpl.py`, `b3_manifest.py`, `b3_scatter.py`, `b3_ramspans.py` | template ptr, manifest live_ram_address, scatter/init RAM zero |
| `b3_rammap.py`, `b3_strings.py` | map literal RAM 0x200019xx; quét chuỗi printable (không có input/EQ/delay/phase) |
| `b3_mode4_table.py`, `b3_eq_mode4.py`, `b3_h9eq.py` | bảng mode04 r31..r36 + EQ H5..H10 (H9 gain 480 band cao) cho nhận xét L/R/bass |
| `r34_bank03_diff.py` | diff template Bank03 (2 byte 0xFE/0xFF) |
| `bank03-template-5blocks.bin` | 1440 byte template theo code mapping (block0 D23E, block1..4 D11E) |
| `bank03-template-dump.txt` | dump 16-byte/block + record map đầy đủ |
| `r34-r35-delay-phase.md` | bổ sung phân tích delay/phase + liên hệ mode04 |

Tất cả script chỉ đọc file local; không mở USB/UART/EEPROM.
