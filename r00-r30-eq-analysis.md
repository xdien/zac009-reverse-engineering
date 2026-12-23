# ZAC-009 (MLPH-EV1.03) — Giải mã EQ r00–r30 (offset 0x000–0x0F7) trong Bank 04

Phạm vi: **chỉ phân tích tĩnh/offline**. Không gửi USB/UART, không ghi thiết bị, không
factory reset, không flash, không dùng app/UI/mạng. Mọi kết luận dưới đây đọc từ các file local:

| Nguồn | Giá trị dùng trong báo cáo |
|---|---|
| `input/flash_64k.bin` | SHA-256 `97a5085c2266c5662e2079731440930fd150f8213fad218578b5ded06b4b2386`; template Bank 04 tại `0x0800C58E + i*0x128` |
| `verified-run/evidence/listing.tsv` | SHA-256 `1deaab52…6819`; mọi địa chỉ VA là VA trong image |
| `verified-run/evidence/decompiled/` + `verified-run/function_map.csv` | đối chiếu listing; ưu tiên listing khi lệch |
| `python-zac009/export-01/bank-04.bin` | mode 02, SHA-256 `f11f8713d85faef971c1391476781f3b3a81c2d93cea28926f92a12c0b61ad72` |
| `preset-mode4/bank-04.bin` | mode 04, SHA-256 `7f615bd046db2df4b8924eb261c8304f2520ea84a137afb828f38d9df1571a0e` |
| `backup-20261222-203654/manifest.json` | mode 02; 10/10 block giống hệt `export-01` từng byte (đã kiểm trong `r31-analysis.md`) |
| `r31-analysis.md`, `r32-analysis.md`, `preset-analysis.md` | phương pháp + call chain nền |

Quy ước độ tin cậy:

- **verified (static)**: thấy trực tiếp trong instruction/byte firmware MCU.
- **unverified (data-based)**: chỉ suy ra từ quan hệ giữa các nguồn dữ liệu; không có consumer trong MCU chứng minh.
- **unverified (peer)**: muốn chốt phải có firmware/khai thác phía DSP peer hoặc app; không có trong `flash_64k.bin`.

Vị trí:

- RAM: `B(i) = 0x20000DA6 + i*0x128`, `i=0..9` (H1..H10).
- Record `r` (8 byte) tại `B(i) + r*8`; `r00..r30` = offset `0x000..0x0F7` (248 byte).
- EEPROM slot `s`: `0x400 + s*0x1120 + 0x5A0 + i*0x128 + r*8`; slot 0 = `0x9A0 + i*0x128 + r*8`.
- Template: `0x0800C58E + i*0x128 + r*8`. Bảng con trỏ `0x0800799C..0x080079C0` và
  `0x08008454..0x08008478` đều chứa `0x0800C58E + i*0x128` (đã đọc literal từ flash).

---

## 1. Kết luận ngắn

1. **Toàn bộ r00–r30 là opaque pass-through ở firmware MCU**, giống r32. Không có instruction
   nào đọc/so/clamp/scale/biến đổi bất kỳ field nào trong `0x000..0x0F7`. MCU chỉ copy raw
   8 byte/record (qua USB A1/A2, EEPROM, template) và gửi raw 8 byte qua USART2.
2. **Field layout 8 byte nhìn từ dữ liệu**: `u16 LE freq @ +0`, `u16 LE gain @ +2`,
   `u16 LE Q/bandwidth @ +4`, `u16 LE @ +6` (luôn 0) — tức `3×u16 + 2 byte 0`.
   Đây là **verified (static)** ở mức “8 byte opaque, không MCU field access”; việc gán
   nghĩa freq/gain/Q là **unverified (data-based)**; ý nghĩa vật lý/đơn vị chính xác ở DSP là
   **unverified (peer)**.
3. **Gain**: mẫu số 600 = mức phẳng. Quan sát 930 record (10 block × 31 band × 3 nguồn):
   gain ∈ `{480..720}` (mode02 min 485 max 720; mode04 min 480 max 625; template 600).
   Đối xứng quanh 600 ±120 ⇒ khớp **0.1 dB/LSB, 600 = 0.0 dB, dải −12.0..+12.0 dB**
   (**unverified (data-based/peer)**). **Không có clamp/limit trong MCU**; hằng `0x1E0`
   (480), `0x2D0` (720) không xuất hiện trong code. Hằng `0x258` (600) chỉ xuất hiện một lần
   tại `0800AB80` cho clamp r31+2, không liên quan EQ.
4. **Q**: template Q=52 (0x34) mọi band; mode02 Q=112 (0x70) mọi band; mode04 Q đa dạng
   `{0,17,40,44,47,86,112,295}`. Nếu đơn vị 0.1/LSB thì Q = 0..29.5 (template 5.2 gần Q≈4.3
   của 1/3-octave; mode04 r05=4.4, r30=29.5) — hợp lý hơn Q×100; nhưng **đơn vị chưa xác
   minh (peer)**. Q **không bắt buộc hằng** vì mode04 có Q khác nhau theo band; MCU không
   enforce Q. Q=0 xuất hiện nhiều ở band phẳng mode04 nhưng không tuyệt đối (có band phẳng
   Q≠0 và band gain≠600 Q=0) ⇒ chưa thể gọi Q=0 là “flat/off” một cách chắc chắn.
5. **Không có BẢNG TẦN SỐ ISO trong MCU/flash** (tìm exact sequence 31 giá trị ISO u16/u32
   trong `flash_64k.bin`: không có). Template chỉ là 10 block giống nhau chứa dãy ISO mặc
   định. Record index `r00..r30` là slot mảng; **tần số lưu thật trong field freq** và có thể
   khác ISO: mode04 block0 có `63,192,18950,14362,775,15392,10968,16753...`; mode02 H7/H8
   có `448` tại r13 và `2094` tại r24. (Đính chính so với gợi ý “dải tần không đổi”.)
6. **Panel UART1 không có lệnh chỉnh EQ r00–r30.** Đã quét TBB A1 `0800B1CC`
   (sub `0x00..0x23`) và A2 `0800AE0A` (kèm các nhánh so sánh 0x0E..0x12, 0x23, 0x51):
   mọi sub chạm Bank 04 chỉ chạm `r31+2` (`+0xFA`). Không sub nào đọc/ghi `0x000..0x0F7`.
7. **USB A1 group 04 record 0x00..0x1E** ghi raw N byte vào `B(block)+record*8`
   (`0800A1A0`, nhánh `0800A368`); record ≤ `0x24` (0..36), block ≤ `0x0A` (0..10!),
   không validate giá trị, không scale/clamp; không kiểm tra `N` so với record/block.
   Với record EQ thông thường N=8.
8. **USB A2 group 04 selector 0x77** trả nguyên 296 byte block từ RAM (`0800822A`), không
   sửa byte; nhánh khác đọc template/EEPROM raw.
9. **USART2 `080098EC`**: group 04 đọc đúng 8 byte `B(block)+record*8+i`, `i=0..7`,
   gửi nguyên trạng; **không scale/clamp/mask**. Bulk `080089E0` gửi 10×36 record
   `0x00..0x23` (r00..r35, gồm trọn 31 record EQ) bằng các frame riêng lẻ.
10. **EEPROM/template `080073F8`** copy nguyên 0x128 byte block hoặc 8 byte record; không
    diễn giải field. `08007370` (chọn preset) gọi `080073F8(1,slot)` từ EEPROM hoặc
    `080073F8(3,slot)` từ template; `08006BC4` (factory/restore) gọi `080073F8(2,slot)`
    template→EEPROM. Tất cả raw.

---

## 2. Field layout r00–r30 (mỗi record 8 byte, offset record `r*8`)

| Offset | Kiểu | Tên đề xuất | Giá trị quan sát (930 record) | Ý nghĩa / đơn vị / range | Evidence firmware | Tin cậy |
|---|---|---|---|---|---|---|
| `+0..+1` | `u16 LE` | `freq` | 20..20000; template đúng dãy ISO 1/3-octave (20..20000 Hz); mode04 có giá trị tuỳ ý 20..20000 (vd 63,192,14362,18950,16753); mode02 H7/H8 r13=448, r24=2094 | **Tần số center (Hz)**; lưu trực tiếp u16, không ×10 (20000 vừa u16; nếu ×10 phải 200000). Không MCU validate/clamp | Không có access riêng; chỉ generic copy/serialize (xem §5) | Physical bytes **verified (static)** pass-through; freq/Hz **unverified (data-based/peer)** |
| `+2..+3` | `u16 LE` | `gain` | 480..720 (mode02 485..720; mode04 480..625; template 600) | **Gain band, 600 = 0.0 dB, 0.1 dB/LSB, dải quan sát −12.0..+12.0 dB** (`480..720 = 600±120`). Không clamp MCU; app/DSP quyết định | Không access riêng; không hằng 480/720 trong code; `0x258` chỉ là clamp r31+2 tại `0800AB80` | Physical **verified (static)**; scale/range **unverified (data-based/peer)** |
| `+4..+5` | `u16 LE` | `Q` (hoặc bandwidth) | `{0,17,40,44,47,52,86,112,295}`; template=52 mọi band; mode02=112 mọi band; mode04 block0-7,9 ∈ `{0,17,44,86,112,295}`, block8 ∈ `{0,40,47,112}` | Ứng viên **Q, 0.1/LSB** (`0..29.5`; template 5.2, mode02 11.2, mode04 1.7..29.5) hoặc bandwidth/scale khác. Q=0 là giá trị đặc biệt chưa rõ (nhiều band phẳng mode04, nhưng có ngoại lệ). Không clamp MCU | Không access riêng; không bảng/hằng liên quan | Physical **verified (static)**; đơn vị/ngữ nghĩa **unverified (data-based/peer)** |
| `+6..+7` | `u16 LE` (hoặc 2×u8) | reserved/unknown | **Luôn `0x0000`** trong toàn bộ 930 record (10 block × 31 band × 3 nguồn) | Chưa rõ: đệm/trường phụ luôn 0; không MCU đọc/ghi riêng | Chỉ nằm trong copy/serialize 8 byte | **verified (static)** luôn 0 trong dữ liệu; ngữ nghĩa **unverified** |

Ghi chú: 8 byte = 3 trường `u16 LE` + 2 byte 0. Không thấy bitfield/byte lẻ nào khác.

---

## 3. 31 band và đối chiếu 3 nguồn

### 3.1 Bảng 31 band (template freq) + giá trị mẫu mode02 block0 / mode04 block0

| r | Template freq (Hz) | Template gain/Q | Mode02 H1 gain/Q | Mode04 H1 freq (nếu khác) | Mode04 H1 gain/Q |
|---|---|---|---|---|---|
| r00 | 20 | 600 / 52 | 600 / 112 | — | 480 / 112 |
| r01 | 25 | 600 / 52 | 600 / 112 | — | 480 / 112 |
| r02 | 32 | 600 / 52 | 621 / 112 | **63** | 593 / 112 |
| r03 | 40 | 600 / 52 | 646 / 112 | — | 625 / 112 |
| r04 | 50 | 600 / 52 | 663 / 112 | — | 600 / 0 |
| r05 | 63 | 600 / 52 | 638 / 112 | — | 600 / 44 |
| r06 | 80 | 600 / 52 | 650 / 112 | — | 600 / 0 |
| r07 | 100 | 600 / 52 | 634 / 112 | **192** | 590 / 86 |
| r08 | 125 | 600 / 52 | 671 / 112 | — | 600 / 0 |
| r09 | 160 | 600 / 52 | 650 / 112 | — | 600 / 0 |
| r10 | 200 | 600 / 52 | 600 / 112 | — | 600 / 0 |
| r11 | 250 | 600 / 52 | 600 / 112 | — | 600 / 0 |
| r12 | 315 | 600 / 52 | 600 / 112 | **20000** | 480 / 0 |
| r13 | 400 | 600 / 52 | 600 / 112 | **18950** | 518 / 0 |
| r14 | 500 | 600 / 52 | 600 / 112 | — | 600 / 0 |
| r15 | 630 | 600 / 52 | 638 / 112 | **14362** | 590 / 112 |
| r16 | 800 | 600 / 52 | 600 / 112 | — | 600 / 0 |
| r17 | 1000 | 600 / 52 | 600 / 112 | **775** | 593 / 112 |
| r18 | 1250 | 600 / 52 | 600 / 112 | — | 600 / 0 |
| r19 | 1600 | 600 / 52 | 600 / 112 | — | 600 / 112 |
| r20 | 2000 | 600 / 52 | 600 / 112 | — | 600 / 112 |
| r21 | 2500 | 600 / 52 | 600 / 112 | — | 600 / 0 |
| r22 | 3150 | 600 / 52 | 600 / 112 | — | 600 / 0 |
| r23 | 4000 | 600 / 52 | 600 / 112 | — | 600 / 112 |
| r24 | 5000 | 600 / 52 | 600 / 112 | **15392** | 592 / 112 |
| r25 | 6300 | 600 / 52 | 600 / 112 | **10968** | 595 / 0 |
| r26 | 8000 | 600 / 52 | 600 / 112 | — | 600 / 0 |
| r27 | 10000 | 600 / 52 | 621 / 112 | **20000** | 480 / 0 |
| r28 | 12500 | 600 / 52 | 596 / 112 | **16753** | 513 / 17 |
| r29 | 16000 | 600 / 52 | 629 / 112 | — | 617 / 112 |
| r30 | 20000 | 600 / 52 | 600 / 112 | — | 592 / 295 |

### 3.2 Thống kê toàn bộ 10 block × 31 band × 3 nguồn

| Nguồn | B6/B7 | Freq | Gain | Q | Quan hệ giữa các block |
|---|---|---|---|---|---|
| Mode02 (`export-01` = backup) | luôn 0 | 20..20000, ISO ở hầu hết; **H7/H8 r13=448, r24=2094** | 485..720 | **112 mọi band** (31/31, 10/10 block) | H1..H6,H9,H10 khác nhau; **H7=H8**, **H9=H10** (từng byte r00–r30) |
| Mode04 (`preset-mode4`) | luôn 0 | 20..20000, nhiều giá trị **không ISO**: block0-7,9 có 10 band lệch (`63,192,20000,18950,14362,775,15392,10968,20000,16753,20000`); block8 có r00=100,r01=26,r03=52,r06=81,r07=27 | 480..625 (block8: 480..621) | `0,17,40,44,47,86,112,295`; block8 `0,40,47,112` | **H1..H8,H10 giống hệt nhau** (r00–r30); **H9 (block8) khác toàn bộ** |
| Template flash | luôn 0 | Dãy ISO 1/3-octave đầy đủ 20..20000 Hz | 600 mọi band | **52 mọi band** | Cả 10 block giống hệt nhau ở r00–r30 |

Ghi chú: “H7=H8”, “H9=H10” ở mode02 là bằng nhau trên **toàn bộ 248 byte r00–r30**, không
phải chỉ gain/Q. Mode04 H1..H8,H10 cũng bằng nhau 248/248 byte.

---

## 4. Trả lời trực tiếp 11 câu hỏi

### Q1. Field layout xác nhận?

- **Có, layout vật lý**: mỗi record 8 byte, đọc tự nhiên `u16 LE [0:2]`, `u16 LE [2:4]`,
  `u16 LE [4:6]`, `u16 LE [6:8]` (trường cuối luôn 0; cũng tương đương `u8 +6`, `u8 +7`).
- **Mức static**: MCU không truy cập từng field; mọi đường chỉ copy/serialize 8 byte thô.
  Vì vậy “8 byte opaque” là **verified (static)**, còn tên `freq/gain/Q` là **unverified
  (data-based)**; hành vi DSP là **unverified (peer)**.

### Q2. Đơn vị gain? 600 = 0 dB? Clamp/scale trong MCU?

- Dữ liệu: template 600 mọi band (phẳng); mode02 485..720, có đúng 720 (+120); mode04
  480..625, có đúng 480 (−120). Tâm 600, hai biên đối xứng ±120 ⇒ **rất khớp 0.1 dB/LSB,
  600 = 0.0 dB, dải làm việc −12.0..+12.0 dB**. **Unverified (data-based/peer)** vì không
  có consumer/scale trong MCU.
- **Không tìm thấy hằng clamp/limit gain trong MCU**: không có `#0x1e0` (480), `#0x2d0`
  (720), `#0x78`/`#0x2d` liên quan. `#0x258` (600) chỉ xuất hiện tại `0800AB80`
  (`cmp.w r3,#0x258`) trong nhánh UART1 tăng r31+2 — **không phải EQ**.
- So với r31: r31+2 cũng mặc định 600 và UART1 dùng ×10/÷10 + clamp 0..600; nhưng **không
  có đường nào nối scale r31 sang r00–r30** (không sub UART1 nào chạm EQ). Việc cùng số 600
  chỉ là quan sát, không chứng minh cùng thang đo; r31 là level/volume per output, r00–r30+2
  là gain band EQ.

### Q3. Q: 112 vs 52 vs 0; đơn vị; có phải const; vì sao mode04 Q=0?

- Template Q=52 mọi band; mode02 Q=112 mọi band — **hằng trong từng nguồn đó**, nhưng
  mode04 Q biến thiên `{0,17,40,44,47,86,112,295}` ⇒ **không phải hằng do firmware/DSP
  bắt buộc**; app/DSP có thể đặt Q riêng từng band (hoặc preset mode04 sinh bởi công cụ khác).
- Đơn vị: nếu **0.1/LSB** thì Q = 0..29.5; template 5.2 (gần Q≈4.32 của 1/3-octave), mode04
  r05 4.4, r04 4.7, r30 29.5 (dải Q parametric hợp lý). Nếu ×100 thì 0.52/1.12/2.95 (cũng
  có thể là bandwidth). **Chưa xác minh (peer)**; không có hằng/bảng tra trong MCU.
- Mode04 Q=0: đa số rơi vào band gain=600 (ví dụ block0: r04,r06,r08..r11,r14,r16,r18,r21,
  r22,r26 = 0), nhưng **không nhất quán**: block0 r12 (g480) và r13 (g518), r25 (g595),
  r27 (g480) cũng Q=0; ngược lại r19,r20,r23 gain=600 nhưng Q=112, r05 gain=600 Q=44.
  Block8: r00 gain=521 Q=0, các band khác Q=112 kể cả band gain=480. Vì vậy Q=0 nhiều khả
  năng là giá trị mặc định/“chưa đặt” của app/peer cho band phẳng, **không phải quy luật
  MCU**; không thể kết luận Q=0 = tắt/flat nếu chưa có firmware peer.

### Q4. MCU có xử lý EQ không (consumer, clamp, đổi giá trị khi panel bấm phím)?

- **Không.** Đã quét toàn bộ xref tới literal base `0x20000DA6` trong `listing.tsv`:
  chỉ có 4 nhóm hàm generic:
  `080073F8` (EEPROM/template copy), `0800802C` (USB A2 read/template),
  `080098EC` (USART2 serializer), `0800A1A0` (USB A1 write), và `0800AAA4`
  (UART1 panel — chỉ truy cập `+0xFA` của r31).
- Không có instruction nào đọc/so/sửa offset `0x000..0x0F7` theo base Bank 04; không có
  bảng tra/scale/clamp; không có hàm nào thay đổi gain/Q/freq khi bấm phím panel hay đổi mode
  (`0800A0C0` chỉ đổi G0/PB9/USART2, không đụng Bank 04).

### Q5. Panel UART1 subcommand có chỉnh EQ không?

- **Không có sub nào chạm `0x000..0x0F7`/record 0..30.**
- A1 (`0800AAA4` → `0800B194`, TBB `0800B1CC`, sub `0x00..0x23`):
  - sub `0x04` → `0800B334..0800B360`: `frame[3]*10` ghi `r31+2` của block 4 và 5
    (`+0x59A`, `+0x6C2`), gửi USART2 `04/4/31` và `04/5/31`, không clamp.
  - sub `0x0B..0x12` → `0800AC60..0800ACCC`: `frame[3]*10` ghi `r31+2` block `sub-0x0B`
    (0..7), `+0xFA`.
  - sub `0x13..0x22` → `0800AB58..0800AB92`: `±1` trên `r31+2`, clamp `0..600` tại
    `0800AB80`; block = `sub-0x0B` (8..23; đã ghi nhận bug vượt Bank 04 ở sub >0x16).
  - các sub còn lại (`0x00..0x03`, `0x05..0x0A`, `0x23`) chỉ chọn preset/mode/global G0/G1,
    không chạm Bank 04.
- A2 (`0800ADF8`, TBB `0800AE0A` + các nhánh so sánh):
  - sub `0x04` → `0800B00A..0800B088`: đọc `r31+2` block 4/5, `udiv #10` trả 2 byte.
  - nhóm sub `0x0B..0x12` (cùng các nhánh rẽ/TBB khác dẫn tới `0800AD54`, vd 0x05..0x07,
    0x0E..0x12) → `0800AD54..0800ADE6`: đọc `r31+2`
    (`ldrh [base + (sub-0x0B)*0x128 + 0xFA]`), `udiv #10`, trả low byte.
  - sub `0x01` preset name, `0x02` preset index, `0x03` G1, `0x23` mode/G0, `0x51` status;
    không chạm EQ.
- Vì vậy **không có lệnh panel nào cho band/channel ± hay ghi freq/gain/Q**. Muốn sửa EQ chỉ
  có đường USB A1 (app/PC) hoặc ghi đè EEPROM/template slot.

### Q6. USB A1 record 0..30 ghi raw N=8? Có validate không?

- Handler group 04: `0800A1A0`, nhánh `0800A368..0800A460` (gọi từ `080097A4` tại
  `0800981C`; frame A1 có slot/group/block/record/length).
- Toạ độ đích: `0x20000DA6 + block*0x128 + record*8` (`0800A3F6..A3FC`).
- **Copy raw `N = frame length` byte** từ payload frame `+0xE` (`0800A402..A40E`); không
  scale, không clamp, không kiểm tra nội dung freq/gain/Q; **không kiểm tra `N`** (vòng copy
  tin `N`). Với record 0..30 (0x00..0x1E), N=8 là ghi đủ 8 byte raw; nếu N≥9 handler coi như
  ghi cả block và gửi lại 36 record (nhưng vẫn copy N byte thô).
- Bounds: `record ≤ 0x24` (0..36; `0800A36E..A370`), `block ≤ 0x0A` (0..10; `0800A368..A36A`).
  **Lưu ý tĩnh**: block=10 được chấp nhận nhưng `0x20000DA6 + 10*0x128 = 0x20001936` (bảng
  tên preset/G0), ngoài Bank 04 ⇒ thiếu kiểm tra `block < 10`; `N` lớn cũng có thể ghi tràn
  sang record/block kế tiếp vì không có check biên. (Không thử nghiệm, chỉ đọc code.)
- Sau ghi: `record != 0x24` → gửi `080098EC(4,block,record)`, set dirty mask
  `0x20 << block` tại `0x20000238` và pending triple `4/block/record`
  (`0800A416..A460`), dọn EEPROM sau bằng `080073F8`.
- Record 0x24 (=36, r36) tồn tại đường ghi USB nhưng không được gửi ngay (`if record==0x24`
  bỏ qua send).

### Q7. USART2 serializer / bulk có scale/validate EQ không?

- `080098EC(group,block,record)`: nhánh `group==04` tại `08009986..0800999A` tính
  `0x20000DA6 + block*0x128 + record*8`, đọc 8 byte `ldrb` vòng `i=0..7`, đóng gói frame
  5A/...; **không scale/clamp/mask/validate**. Với record 0x00..0x1E gửi nguyên freq/gain/Q.
- Bulk `080089E0`: loop `block 0..9`, `record 0..0x23` (36 record: r00..r35) gọi
  `080098EC(4,block,record)` (có delay `0800614E`), tức gửi **toàn bộ r00–r30** và r31–r35;
  không gửi r36. Không biến đổi byte.
- Startup probe `08008E94..08008E9A` chỉ gửi `080098EC(4,0,0x1F)` (r31 block0), không đụng EQ.
- Không có consumer nào khác trong MCU; DSP peer nhận raw 8 byte và tự tính toán EQ.

### Q8. EEPROM/template copy?

- `080073F8(param_1, slot)`:
  - `param_1=0`: RAM → EEPROM theo dirty mask; block đủ 0x128 byte hoặc record 8 byte.
  - `param_1=1`: EEPROM → RAM 0x128 byte block (theo mask).
  - `param_1=2`: template flash → EEPROM slot (10×0x128, dùng con trỏ `0800799C..C0`).
  - `param_1=3`: template flash → RAM (10× `08005124(RAM_block, template_ptr, 0x128)`).
  - Tất cả dùng `08006B48`/`08006A10`/`08005124` copy nguyên byte, không đọc/ghi field EQ.
- Địa chỉ EEPROM slot 0 cho block i: `0x9A0 + i*0x128`; slot s: `0x400 + s*0x1120 + 0x5A0
  + i*0x128` (`+0x5A0` trong slot; `080073F8` dùng bảng offset +0x5A0,+0x6C8,...,+0x1008).
- Template: `0x0800C58E + i*0x128`; hai bảng con trỏ `0800799C..C0` và `08008454..78` đều
  trỏ đúng 10 block này (đã kiểm literal). `08007370` gọi `080073F8(1,slot)` nếu slot hợp lệ,
  ngược lại `080073F8(3,slot)` lấy template → RAM, sau đó gọi bulk `080089E0` và flush
  `080073F8(0)`. `08006BC4` (factory/restore) gọi `080073F8(2,slot)` template→EEPROM.

### Q9. Có bảng tần số ISO không? Index là band?

- **Không có bảng ISO trong MCU/flash.** Tìm chuỗi 31 u16/u32 của dãy ISO 20,25,32,...20000
  trong `flash_64k.bin`: không tìm thấy (`-1`); không có literal/address table nào trong code.
- Record index `r00..r30` chỉ là vị trí slot trong mảng 8 byte; **freq là field dữ liệu**.
  Template đặt sẵn dãy ISO 1/3-octave (r00=20 Hz, r01=25 Hz,... r30=20000 Hz), nhưng dữ liệu
  thực có thể khác ISO (mode02 H7/H8 r13=448, r24=2094; mode04 block0 nhiều giá trị lạ;
  mode04 block8 r00=100,...). Panel không có lệnh sửa, nhưng app/USB ghi raw được.

### Q10. Khác biệt mode02 vs 04 vs template; max/min; có bằng chứng MCU clamp?

- **Khác biệt dữ liệu**:
  - Template: mọi block giống nhau; freq ISO 31 band; gain 600 (0 dB) mọi band; Q 52 (0x34)
    mọi band; b6=b7=0.
  - Mode02: mỗi block EQ khác nhau; H7=H8, H9=H10; freq ISO trừ 2 ngoại lệ ở H7/H8; gain
    485..720 (có chạm +12 dB); Q **112 (0x70) mọi band**, kể cả band gain 600.
  - Mode04: H1..H8,H10 dùng chung 1 EQ curve (248 byte r00–r30 giống hệt nhau);
    H9 (block8) khác hoàn toàn; freq có giá trị không ISO; gain 480..625 (chạm −12 dB);
    Q đa dạng gồm 0,17,40,44,47,86,112,295.
- **Max/min quan sát**: gain 480..720; Q 0..295; freq 20..20000; b6/b7 0..0.
- **Không có bằng chứng MCU clamp gain/Q**: không hằng 480/720/295/52/112, không `cmp`
  hay bảng; mọi clamp nếu có nằm ở peer DSP/app (**unverified peer**). Chỉ có clamp 600
  cho r31+2 (`0800AB80`), không áp cho EQ.

### Q11. Liên hệ H9/H5/H6/H7/H8 (mode02/mode04) và đính chính quan sát

- **Mode02**:
  - **H5 (block4)**: EQ **phẳng hoàn toàn** (all gain 600, Q112); r32 `(20,100)` sub;
    `r31[0]=1` nhưng r33 không lane → im trong test.
  - **H6 (block5)**: EQ phẳng từ 20 Hz đến 1000 Hz (r00–r17 = 600), chỉ chỉnh từ r18
    (1250 Hz) đến r30 (20 kHz): r18=605, r19=576, r20=625, r21=572, r22=518, r23=547,
    r24=576, r25=538, r26=654, r27=671, r28=671, r29=559, r30=576. Phù hợp **H6 là kênh
    cao/tweeter (1 kHz..16 kHz)**; r32 H6 = `(1000, 256, 16000, 256)` (HPF 1 kHz).
  - **H7 và H8 (block6,7)** có EQ **giống hệt nhau** (248/248 byte), kể cả 2 tần số lệch
    ISO `r13=448`, `r24=2094`; gain nổi bật r00=708 (+10.8 dB @20 Hz), r03=720 (+12 dB
    @40 Hz), r13=651, r24=635, r25=675, r26=613, r27=605, các band còn lại 600; r32 cùng
    `(60,256,16000,256)`. Vì H8 thực tế là full-range (đính chính), **H8 khớp H7/full-range**
    và không mâu thuẫn EQ (trước đây “H8 sub” là do r32 chưa đủ để phân biệt).
  - **H9/H10 (block8,9)** EQ **giống hệt nhau**, hình cong khác H7/H8: boost mạnh 40–100 Hz
    (r03..r08 khoảng +4.6..+9.6 dB), cắt 20 Hz (−11.5 dB), và vài band đơn lẻ bị cắt
    (r11=250 Hz 551 = −4.9 dB; r17=1000 Hz 551; r19=1600 Hz 559; r24=5000 Hz 559); r32 cả hai
    `(20,256,100,256)` → sub; r31 H9[0]=1, H10[0]=0; r35 H9/H10 dạng B. Khớp H9/H10 là sub.
- **Mode04** (đã đính chính: H8 full-range; H9/H10 sub):
  - **H8 (block7)**: EQ giống hệt H1–H7,H10 (không khác gì H7 ngoài r34[0]/metadata) → full-range
    là nhất quán; r32 H8 `(60,256,16000,256)` giống H7.
  - **H9 (block8)**: EQ **duy nhất khác cả 9 block còn lại**: các band thấp được chỉnh riêng
    (r00 freq100 g521 Q0; r01 26/590 Q112; r02 20/600 Q112; r03 52/621 Q112; r04 20/480 Q47;
    r05 63/480 Q40; r06 81/582 Q112; r07 27/616 Q112; r08 125/573 Q112; r09 160/480 Q112;
    r10 200/510 Q112; r11..r30 gain=480 (−12 dB) Q=112). Đây là **bằng chứng dữ liệu mạnh**
    giải thích H9 bị nghe như sub/cắt cao (20–250 Hz) dù r32 của H9 là `(20,768,20000,768)`
    (LPF 20 kHz) — không phải chỉ “lọc bằng đường khác”: chính EQ r00–r30 của H9 tạo roll-off
    lớn từ vùng 160 Hz trở lên. Mức cắt/độ dốc thực tế vẫn **unverified (peer)** (chưa có
    firmware DSP).
  - **H10 (block9)**: EQ **giống hệt H8/H7/...** (blocks 0–7,9), r32 giống H8
    `(60,256,16000,256)`, chỉ khác r33 (lane5) và r34[0]=5. Vì vậy quan sát H10 sub
    (80–1000 Hz) **không giải thích được bằng r00–r30 hay r32**; khả năng do loa vật lý gắn
    output, hoặc peer DSP dùng r34[0]/lane5, hoặc đường khác — **unverified (peer)**.

---

## 5. Call chain / địa chỉ chính (VA trong image)

```
RAM Bank04: B(i)=0x20000DA6 + i*0x128 (i=0..9); r00..r30 = +0x000..+0x0F7
EEPROM slot s: 0x400 + s*0x1120 + 0x5A0 + i*0x128 + r*8  (slot0 block0 = 0x9A0)
Template: 0x0800C58E + i*0x128 + r*8; ptr tables 0x0800799C..C0 / 0x08008454..78

USB A1 (host ghi) 080097A4 → 0800981C bl 0800A1A0
  group 04: 0800A368..A460 (block≤0x0A, record≤0x24)
    copy raw N byte frame+0xE → B(block)+record*8
    record≠0x24: 080098EC(4,block,record) + dirty mask 0x20<<block (0x20000238)
                 pending triple 0x200001E4..E6
USB A2 (host đọc) 0800980E bl 0800802C
  group 04: 080081E8..0822A selector 0x77 → copy raw 0x128 byte từ B(block)
  nhánh khác: template ptr 08008454..78 / EEPROM raw
USART2 serializer 080098EC(4,block,record)
  0800998A..0800999A → 8 byte B(block)+record*8 → frame 5A → 08009A4C
  bulk 080089E0: loop block 0..9, record 0..0x23 → gọi 080098EC
  startup probe 08008E94: 080098EC(4,0,0x1F)
EEPROM/template 080073F8(param,slot)
  p=0 RAM→EEPROM (0x128 block hoặc 8 byte record)
  p=1 EEPROM→RAM; p=2 template→EEPROM; p=3 template→RAM
  gọi từ 08007370 (chọn preset: 1 hoặc 3; sau đó 080089E0; flush 0)
         và 08006BC4 (factory/restore: 2)
Panel UART1 0800AAA4 → 0800B194 (A1, TBB 0800B1CC) / 0800ADF8 (A2, TBB 0800AE0A)
  chỉ chạm Bank04 tại +0xFA (r31+2):
    A1: 0800B334 (sub 0x04, block4&5, ×10) / 0800AC60 (sub 0x0B..0x12, block0..7, ×10)
        / 0800AB58 (sub 0x13..0x22, ±1 clamp 0..600)
    A2: 0800B00A / 0800AD54 (÷10)
  KHÔNG có sub nào đọc/ghi 0x000..0x0F7
```

- Chỉ có 4 nhóm hàm dùng literal base `0x20000DA6`: `080073F8`, `0800802C`, `080098EC`,
  `0800A1A0` (generic copy/serialize); `0800AAA4` chỉ dùng base cho `+0xFA`.
- Không có instruction nào trong toàn listing đọc/ghi displacement `0x000..0x0F7` từ Bank04;
  các immediate nhỏ trong các hàm trên là field điều khiển/khung frame (`0x0C`, `0x0E`,
  `0x14`, `0x18`, ...) hoặc thanh ghi/stack, không phải field EQ.

---

## 6. Giới hạn / unverified / cảnh báo static

1. **Không có firmware peer DSP** trong `flash_64k.bin`. Mọi tên gọi freq/gain/Q, đơn vị
   Hz/0.1 dB/0.1 Q, đáp ứng lọc, dải clamp thực tế ở DSP đều **unverified (peer)**; chỉ
   encoding + pass-through MCU là verified static.
2. **Field layout**: MCU không parse field nên không có bằng chứng static về `u16` so với
   `u8` hay thứ tự field; layout `3×u16 + 2 byte 0` là suy luận từ dữ liệu 3 nguồn.
3. **Mode04 có freq không ISO** (63,192,14362,18950,15392,10968,16753,...) và 8/10 block
   dùng chung cùng một EQ; điều này chứng minh `freq` là dữ liệu có thể khác ISO, không
   phải index cố định. Không có bằng chứng MCU sinh các giá trị này; nhiều khả năng app/PC
   đã ghi preset (đường cụ thể **unverified data-based**).
4. **Q=0** không thể kết luận chắc chắn là “band tắt” hay “flat”: có mẫu trái ngược trong
   mode04 (xem Q3). Cần firmware peer hoặc thực nghiệm.
5. **Bounds USB A1 group 04** (static, chưa thử): `block=10` được chấp nhận và trỏ ra ngoài
   Bank 04 (`0x20001936`); `record=0x24` được chấp nhận; `N` không được kiểm tra so với
   record/block. Đây là lỗi/thiếu validate tĩnh, không dùng để ghi thiết bị.
6. **Không có consumer/clamp/scale/bảng ISO/mode-map cho EQ trong MCU** — kết luận static
   dựa trên toàn bộ `listing.tsv` + literal pool; nếu có code chạy từ RAM tải động hoặc phần
   firmware ngoài `flash_64k.bin` thì ngoài phạm vi.

---

## 7. Script offline tái lập

Tất cả chỉ đọc file local, không chạm thiết bị:

- `eq_dump.py`: parse r00–r30 cho mode02/mode04/template, in layout/giá trị 3 nguồn, thống
  kê min/max và kiểm b6/b7.
- `eq_compare.py`: so sánh block, in bảng khác biệt r00–r30, dump block8 mode04, kiểm
  min/max toàn bộ.
- `eq_hex.py`: hexdump 31 record block0/block8 mode02/mode04.
- `eq_iso_lookup.py`: tìm bảng ISO trong flash + ma trận bằng nhau giữa 10 block mỗi nguồn.
- `eq_static.py`: quét literal base `0x20000DA6`, absolute refs Bank04, bracket offsets nhỏ,
  các hằng 480/720/600/52/112/295...
- `eq_deep_scan.py`: lọc bracket offset nhỏ trong các hàm Bank04.
- `eq_listing.py`: truy vấn `listing.tsv` theo khoảng VA/regex.
- `eq_literals.py`: đọc literal pool template pointers `0800799C..`, `08008454..`, bảng
  UART1/A2/USB/serializer.
- `eq_dump.txt`, `eq_compare.txt`, `eq_static.txt`, `eq_deep_scan.txt`: kết quả chạy lại.
