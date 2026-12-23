# ZAC-009 (MLPH-EV1.03) — Giải mã record r31 (offset 0xF8) trong Bank 04

Phạm vi: **chỉ phân tích tĩnh/offline**. Không gửi lệnh USB/UART, không ghi thiết bị,
không factory reset, không flash, không dùng app/UI/mạng. Nguồn đã đọc:

| Nguồn | Giá trị dùng trong báo cáo |
|---|---|
| `input/flash_64k.bin` | SHA-256 `97a5085c…b2386`; template Bank 04 tại `0x0800C58E + i*0x128` |
| `verified-run/evidence/listing.tsv` | SHA-256 `1deaab52…6819`; mọi địa chỉ VA dưới đây là VA trong image |
| `verified-run/evidence/decompiled/0800aaa4.c`, `0800a1a0.c`, `080098ec.c` | đối chiếu listing (ưu tiên listing khi lệch) |
| `python-zac009/export-01/bank-04.bin` | mode 02, SHA-256 `f11f8713…ad72` |
| `backup-20261222-203654/manifest.json` (`bank_04_block_0..9`) | mode 02; đã kiểm 10/10 block **giống hệt** `export-01` từng byte |
| `preset-mode4/bank-04.bin` | mode 04, SHA-256 `7f615bd0…1a0e` |

Quy ước độ tin cậy:

- **verified (static)**: thấy trực tiếp trong instruction/byte firmware.
- **unverified (data-based)**: chỉ suy ra từ quan hệ giữa giá trị export/template và
  quan sát âm thanh lịch sử; chưa có consumer trong firmware MCU chứng minh.
- **unverified (peer)**: muốn chốt phải có firmware/khai thác phía DSP peer; không có
  trong `flash_64k.bin`.

Vị trí: `B(i) = 0x20000DA6 + i*0x128`, `i = 0..9` (H1..H10 theo thứ tự export);
r31 nằm tại `B(i)+0xF8..0xFF`, tức record 31 (`0x1F`), 8 byte. EEPROM slot s:
`0x9A0 + s*0x1120 + i*0x128 + 0xF8` (slot 0: `0x0A98 + i*0x128`).

---

## 1. Kết luận ngắn

1. **r31+2..+3 (`B+0xFA`) là trường duy nhất trong r31 được firmware MCU chủ động
   đọc/ghi/kiểm tra.** Đó là `u16 LE` gọi là "mức/level" theo đường panel UART1:
   - Panel ghi: `raw = byte * 10` (×10), không clamp ở nhánh đặt trực tiếp.
   - Panel đọc: `display = raw / 10` (÷10).
   - Nút tăng/giảm: `raw ± 1`, clamp `0..600` (chỉ nhánh này mới clamp).
   - `600` lưu trong preset ⇒ panel hiển thị `60`; USART2 vẫn gửi nguyên `58 02`.
   - Encoding/scale/range ở MCU: **verified (static)**. Đơn vị vật lý (dB? 0.1 dB?
     gain steps? volume?) **unverified (peer)**; dữ liệu phù hợp với thang 0.1 đơn vị,
     tối đa 60.0 (ví dụ 0..60.0 dB hoặc -60.0..0 dB tùy quy ước), không phải 0.5 dB
     hay 0..100% (nếu 0.1% thì trần sẽ là 1000).
2. **r31+0 là ứng viên mạnh nhất cho enable/active per output, polarity `1 = bật/cho
   phép`, `0 = tắt`** — **unverified (data-based)** ở phía DSP, nhưng rất nhất quán:
   mode 02 chỉ H3 (`r31[0]=1`) phát trong nhóm H1..H4 có cùng r33/r35; mode 04 mọi
   block `r31[0]=1` nên khác biệt phát/im chỉ còn do routing r33 (+ r35/H9).
   Firmware MCU **không** đọc/test byte này; nó chỉ copy/lưu/phát nguyên sang USART2.
3. **Không có consumer nào trong MCU cho r31+1, +4, +5, +6, +7.** Chỉ có đường copy
   generic (USB/EEPROM/template/bulk) và serializer 8 byte. Mọi ngữ nghĩa của các byte
   này nằm ở peer DSP (không có firmware peer).
4. **r31+6 (`0/1`)** chỉ bằng `1` tại đúng một mẫu: H1 mode 02 (đồng thời `r31[0]=0`).
   Dữ liệu **không đủ** để gọi là mute hay phase hay cờ khác. Nếu là mute thì "khớp";
   nếu là phase thì **không mâu thuẫn**, vì H1 đã off vì `r31[0]=0` trước đó — byte +6
   không cần phải giải thích việc H1 off. Ứng viên "solo" ít nhất quán (nếu `[6]=1`
   là solo thì H3 đã không phát khi H1 solo).
5. **r31+7 = 0x06 là hằng số** trong toàn bộ 30 mẫu quan sát (10 block mode 02, 10
   block mode 04, 10 block template), nhưng ngữ nghĩa **unverified**: có thể là mã
   loại/phiên bản record, enum, hoặc cờ; không có biến thiên để phân biệt. Dạng bitfield
   `0x06` (bit1+bit2) không có bằng chứng.
6. **r31+1, +4, +5 luôn `0x00`** trong cả 30 mẫu + 10 template; MCU không truy cập trực
   tiếp. Có thể là byte đệm/high byte của trường u16, hoặc trường khác luôn 0 ở cấu
   hình hiện tại. Chưa thể gán nghĩa (đặc biệt `[4:6]` có thể là một `u16` delay/khác
   đang 0 — **unverified**).
7. **Không tìm thấy trường phase được chứng minh** trong r31. Nếu phase tồn tại trong
   r31 thì ứng viên duy nhất là `[6]` hoặc một phần của `[4:6]`; đều chưa có evidence.
8. **USART1 và USART2 khác nhau:** USART1 (panel) mới có ×10/÷10 cho r31+2; USART2
   (peer DSP) **không scale, không clamp, không mask nội dung** — gửi nguyên 8 byte
   record 04/block/31. USB đọc/ghi và EEPROM cũng raw byte.

---

## 2. Bảng field layout r31 (8 byte, offset record 0xF8)

| Byte | Kiểu đề xuất | Giá trị quan sát | Ý nghĩa kết luận | Bằng chứng firmware | Tin cậy |
|---|---|---|---|---|---|
| `[0]` | `u8` (hoặc low byte của `u16 [0:2]`) | mode02: 5 block =1, 5 block=0; mode04: tất cả =1; template: tất cả =1 | **Enable/active per output (đề xuất), 1=bật, 0=tắt**. Không phải consumer MCU; peer DSP phải diễn giải | Không có xref đọc/test trong MCU; chỉ generic copy `0800A3F4–A410`, serializer `08009986–999A`, EEPROM `080073F8`. Địa chỉ không có instruction `cmp/tst` với `B+0xF8` | **unverified (data-based)** cho ngữ nghĩa; verified (static) cho việc MCU không xử lý |
| `[1]` | `u8` (hoặc high byte của `u16 [0:2]`) | Luôn `0x00` (30 mẫu + template) | Không xác định; luôn 0; có thể là padding/high byte của cờ `[0:2]` | Cùng đường copy/serialize; không có xref riêng | verified (static) là luôn 0 trong dữ liệu; ngữ nghĩa chưa rõ |
| `[2]` | low byte `u16 LE [2:4]` | `0x58` (600) mọi block/mọi mode/template | **Level/volume (đề xuất) per output**; panel ×10/÷10; clamp 0..600 ở nhánh ±; raw u16 LE | Ghi: `0800B342/B346` (block 4/5, ×10), `0800AC7A–AC86` (block 0..7, ×10), `0800AB7A–AB88` / `0800AC28–AC2E` (±1, clamp); Đọc: `0800B04A–B060` (block4, ÷10), `0800ADAC–ADB8` (block = sub−0xb, ÷10); serialize raw `08009986–999A` | **verified (static)** encoding/range/clamp/scale; **unverified (peer)** đơn vị vật lý & tên volume/gain |
| `[3]` | high byte `u16 LE [2:4]` | `0x02` (⇒ `0x0258`) | High byte của level; cùng trường với `[2]` | Như trên (truy cập `ldrh/strh` 16-bit tại `+0xFA`) | verified (static) |
| `[4]` | `u8` thấp của `u16 LE [4:6]` (đề xuất) | Luôn `0x00` | Không xác định; có thể là trường `u16` khác (ví dụ delay/khác) luôn 0 | Generic copy/serialize; không xref riêng | verified (static) luôn 0; ngữ nghĩa chưa rõ |
| `[5]` | `u8` cao của `u16 LE [4:6]` | Luôn `0x00` | Như `[4]` | Như trên | như trên |
| `[6]` | `u8` | mode02 H1 = `0x01`; tất cả 29 mẫu còn lại = `0x00` | **Không xác định**: mute (1=muted) hoặc phase (1=đảo) hoặc cờ khác. Chỉ 1 mẫu =1 và trùng H1 `[0]=0` | Không xref riêng trong MCU; chỉ copy/serialize. Không thể suy từ firmware | **unverified (data-based)**; chưa đủ bằng chứng chọn mute/phase |
| `[7]` | `u8` | Luôn `0x06` (30 mẫu + template) | Hằng số trong dữ liệu hiện có; chưa rõ enum/type/version/bitfield | Không xref riêng; chỉ copy/serialize | verified (static) là hằng số 6 trong mọi mẫu; ngữ nghĩa **unverified** |

Ghi chú cấu trúc: các record cùng họ trong block (r31..r35) đều dùng các trường `u16`
ở offset chẵn và 1–2 byte cờ ở cuối (ví dụ r34 `[0:2]` = id, r35 `[0:2]` = 0x01A4).
Vì vậy cách đọc tự nhiên của r31 là `u16 [0:2]`, `u16 [2:4]`, `u16 [4:6]`, `u8 [6]`,
`u8 [7]`; nhưng dữ liệu chỉ có `[0]=0/1`, `[1]=0` nên **không thể phân biệt** `[0]`
là `u8` riêng hay low byte của `u16` — **unverified**.

---

## 3. Bảng giá trị ở 2 mode và template

`r31 = [0] [1] [2] [3] [4] [5] [6] [7]`; giá trị hex từng byte:

| Block | Mode 02 (`export-01` = `backup`) | Mode 04 (`preset-mode4`) | Template flash (`0x0800C58E + i*0x128`) |
|---|---|---|---|
| 0 (H1) | `00 00 58 02 00 00 01 06` | `01 00 58 02 00 00 00 06` | `01 00 58 02 00 00 00 06` |
| 1 (H2) | `00 00 58 02 00 00 00 06` | `01 00 58 02 00 00 00 06` | `01 00 58 02 00 00 00 06` |
| 2 (H3) | `01 00 58 02 00 00 00 06` | `01 00 58 02 00 00 00 06` | `01 00 58 02 00 00 00 06` |
| 3 (H4) | `00 00 58 02 00 00 00 06` | `01 00 58 02 00 00 00 06` | `01 00 58 02 00 00 00 06` |
| 4 (H5) | `01 00 58 02 00 00 00 06` | `01 00 58 02 00 00 00 06` | `01 00 58 02 00 00 00 06` |
| 5 (H6) | `00 00 58 02 00 00 00 06` | `01 00 58 02 00 00 00 06` | `01 00 58 02 00 00 00 06` |
| 6 (H7) | `01 00 58 02 00 00 00 06` | `01 00 58 02 00 00 00 06` | `01 00 58 02 00 00 00 06` |
| 7 (H8) | `01 00 58 02 00 00 00 06` | `01 00 58 02 00 00 00 06` | `01 00 58 02 00 00 00 06` |
| 8 (H9) | `01 00 58 02 00 00 00 06` | `01 00 58 02 00 00 00 06` | `01 00 58 02 00 00 00 06` |
| 9 (H10) | `00 00 58 02 00 00 00 06` | `01 00 58 02 00 00 00 06` | `01 00 58 02 00 00 00 06` |

Tóm tắt biến thiên:

- `[0]`: mode 02 = `{0: H1,H2,H4,H6,H10; 1: H3,H5,H7,H8,H9}`; mode 04/template = 1 mọi block.
- `[6]`: chỉ `H1` mode 02 = 1; còn lại 0.
- `[2:4]`: `0x0258 = 600` mọi block/mọi mode/template.
- `[1]`, `[4]`, `[5]`: 0 mọi nơi; `[7]`: 6 mọi nơi.
- `export-01` (mode 02) và 10 block backup 2026-12-22 20:36:54 giống hệt nhau 10/10
  block (đã kiểm byte-by-byte bằng script offline).

---

## 4. Đường đọc/ghi trong firmware MCU

### 4.1 Bản đồ đường đi tổng quát

```
Main loop 0800C1EC
 ├─ gọi foreground UART1 0800AAA4 (kiểm flag 0x2000016F == 1)
 │    ├─ A1 (panel ghi) -> 0800B194, TBB theo frame[1] (0x200007D2)
 │    │    ├─ sub 0x04          -> 0800B334..0800B360  (r31+2 blocks 4 & 5, ×10, no clamp)
 │    │    ├─ sub 0x0B..0x12    -> 0800AC60..0800ACCC  (r31+2 block sub-0x0b = 0..7, ×10, no clamp)
 │    │    └─ sub 0x13..0x22    -> 0800AB58..0800AB92  (±1, clamp 0..600, block = sub-0x0b = 8..23)
 │    └─ A2 (panel đọc)  -> 0800ADF8
 │         ├─ sub 0x04          -> 0800B00A..0800B088  (block4 r31+2 ÷10, trả 2 byte)
 │         └─ sub 0x0B..0x12    -> 0800AD54..0800ADE6  (block sub-0x0b ÷10, trả 1 byte low)
 ├─ USB A1 group 04 record 0x1F -> 0800A1A0: copy N byte raw vào RAM, gửi USART2, dirty, flush EEPROM
 ├─ USB A2 group 04 selector 0x77 -> đọc 296 byte raw từ RAM (không đổi byte)
 ├─ bulk/startup 080089E0: 10 block × 36 record 04/b/0..0x23 (có r31) -> USART2, không mask
 ├─ startup probe 08008E94: gửi 04/0/31 (r31 block0) rồi chờ marker status 0x200001C0
 └─ flush 080073F8: RAM -> EEPROM slot s (copy 296 byte hoặc record 8 byte)
USART2 serializer 080098EC -> 08009986..080099CA -> 08009A4C
    đọc 8 byte B(block)+8*record, phát nguyên thứ tự, không scale/clamp/mask
```

### 4.2 Đoạn `0x0800B342/B346` và phép ×10 — giải thích chi tiết

Đây là nhánh **A1 subcommand `0x04`** của panel UART1 (frame 6 byte tại
`0x200007D2`; `frame[0]=0xA1`, `frame[1]=0x04`, `frame[2]=echo/index`,
`frame[3]=value`; `frame[5]=XOR(frame[0..4])` — kiểm tại `0800AAA4` lines:
`0800AAB4–AAC8`). Tại `0800B1BE–B1C0`, firmware nạp `r0 = frame[3]` (byte giá trị
unsigned), rồi TBB `0800B1CC` nhảy tới `0800B334` cho sub `0x04`:

- `0800B334`: `ldr r1,[0x0800B5B0]` → `r1 = 0x20000DA6` (base Bank 04, literal đã
  kiểm là `0x20000DA6`).
- `0800B336`: `add.w r0,r0,r0,lsl #2` → `r0 = 5 × value`.
- `0800B33A`: `movw r2,#0xFFFF`.
- `0800B33E`: `and.w r0,r2,r0,lsl #1` → `r0 = (10 × value) & 0xFFFF` (16-bit wrap,
  `value` 8-bit nên max 2550, không tràn).
- `0800B342`: `strh.w r0,[r1,#0x59A]` → VA `0x20001340`.
  `0x59A = 4*0x128 + 0xFA` ⇒ **r31+2 của block index 4 (H5)**.
- `0800B346`: `strh.w r0,[r1,#0x6C2]` → VA `0x20001468`.
  `0x6C2 = 5*0x128 + 0xFA` ⇒ **r31+2 của block index 5 (H6)**.
- `0800B34A–0800B360`: gọi `080098EC(4,4,0x1F)` (USART2 gửi record 04/4/31), delay
  `0800614E(2)`, rồi `080098EC(4,5,0x1F)` (04/5/31).
- `0800B364–0800B380`: dirty/save: `*0x20000200=0` (flush cả block),
  `*0x200001D8=1`, `*0x200001F4=0`, `*0x20000238 |= 0x600` (bit `0x20<<4` và
  `0x20<<5`), `*0x200001D9=1`, `*0x200001F6=0`; `0800B382–B38A` + `0800B3CE` đặt
  pending resend triple `0x200001E4=4`, `0x200001E5=5`, `0x200001E6=0x1F` (resend
  nền chỉ định block5; block4 đã gửi ngay ở trên).
- Không có clamp `600` trong nhánh này; `value` do panel gửi (0..255) cho phép lưu
  tới 2550 (wrap 16-bit không xảy ra vì 2550 < 65536). Nhánh này ghi **hai** block
  4 và 5 cùng giá trị (ý nghĩa "cặp output 4/5" **unverified**; chỉ biết từ code).

Các nhánh liên quan khác cùng cơ chế:

- **A1 sub `0x0B..0x12`** (`0800AC60`): `frame[3]` ×10 (cùng chuỗi
  `r0 + r0<<2` rồi `lsl #1` tại `0800AC7A–AC82`) → `strh [base + (sub−0x0B)*0x128
  + 0xFA]` tại `0800AC86`; gửi `080098EC(4,block,0x1F)` tại `0800AC90`; dirty mask
  `0x20<<block` tại `0800ACA4–ACB4`; pending triple `4/block/0x1F` tại
  `0800ACC0–ACCC`. Không clamp. Block = `sub−0x0B` = 0..7.
- **A1 sub `0x13..0x22`** (`0800B75E..0800B7F4` → `0800AB58`): nhận `r0=1` (sub lẻ)
  là tăng, `r0=0` (sub chẵn) là giảm. `0800AB58–AB60`: `block = frame[1] − 0x0B`
  (u8); `0800AB6C–AB74`: địa chỉ `base + block*0x128`; `0800AB7A` đọc `ldrh` tại
  `+0xFA`. Tăng: nếu `u16 < 0x258` (600) thì `+1` (nhánh `0800AB7E–AB88`); không
  tăng khi đã ≥600. Giảm: nếu khác 0 thì `−1` (`0800AC28–AC32`). Sau đó gửi
  `080098EC(4,block,0x1F)`, delay 2, set dirty. **Đây là nơi duy nhất clamp
  `0..600`.**
- **A2 sub `0x04`** (`0800B00A–0800B088`): đọc `ldrh [0x20000DA6+0x59A]` =
  block4/r31+2, `udiv r4,r0,#10` (`0800B04E`), gửi 2 byte thương số (low, high).
- **A2 sub `0x0B..0x12`** (`0800AD54–0800ADE6`): `block = frame[1] − 0x0B`,
  `ldrh [base + block*0x128 + 0xFA]` (`0800ADAC`), `udiv #10` (`0800ADB0`), gửi
  low byte (`0800ADB4–ADB8`).

⇒ **×10/÷10 chỉ là quy đổi giữa số hiển thị của panel (0..60) và số lưu raw
(0..600)**. Firmware lưu 600 raw; panel đọc 600/10 = 60. USART2/USB/EEPROM không
qua phép chia/nhân này.

**Bug/giới hạn tĩnh của nhánh ±:** `block = frame[1] − 0x0B` cho sub `0x13..0x22`
cho ra block 8..23. Bank 04 chỉ có block 0..9 (`0x20000DA6..0x20001936`), nên
sub `0x17..0x22` (block 10..23) sẽ đọc/ghi ngoài Bank 04 vào vùng kế cận (từ
`0x20001936`, bảng tên preset); ngoài ra địa chỉ chẵn/lẻ đều tính cả 0xFA nên tràn
vùng. Với thiết bị 10 output, chỉ block 8/9 (sub `0x13..0x16`) còn nằm trong Bank 04;
bản thân cặp lệnh ± cho block 8/9 cũng bất đối xứng trong code hiện tại (sub `0x13`
tăng block8, `0x14` giảm block9...). **Không dùng các sub này để ghi; ghi nhận là lỗi
tĩnh có sẵn.**

### 4.3 Đường USART2 (peer DSP) và USB/EEPROM

- **USART2 serializer `FUN_080098EC`**: với group `04`, `08009986–0800999A` tính
  `0x20000DA6 + block*0x128 + record*8`, đọc lần lượt 8 byte (`ldrb` trong vòng tại
  `08009998`), copy nguyên vào payload 12..19; `08009A4C` ghi ra `USART2 DR`.
  **Không biến đổi giá trị, không áp ×10/÷10, không clamp, không test bit.** xác nhận
  r31 được truyền nguyên trạng, kể cả `[0],[1],[4],[5],[6],[7]`.
- **USB A1 group 04 record 0x1F, slot 0, N=8**: `FUN_0800A1A0` copy raw N byte từ
  frame vào `B(block)+0xF8`, sau đó gọi `080098EC(4,block,0x1F)` và lên lịch flush
  EEPROM (`0800A3F4–A486`; xem chi tiết r33). Không có nhánh riêng cho record 31;
  không clamp/scale/validate nội dung.
- **USB A2 read block**: đọc raw 296 byte từ RAM (`0800822A–0823C`, selector `0x77`);
  không sửa byte.
- **EEPROM flush `FUN_080073F8`**: copy 296 byte block hoặc 8 byte record (theo cờ
  `0x20000200/0x20000201`) ra EEPROM tại `0x9A0 + s*0x1120 + block*0x128 + 0xF8`
  (slot 0: `0x0A98 + block*0x128`); đọc lại startup/template không diễn giải byte.
- **Startup probe** `08008E94–08008E9A`: gửi `080098EC(4,0,0x1F)` (record 31 block 0)
  trước khi chờ marker status `0x200001C0` (`08008F0C`); đây chỉ là frame probe,
  không sửa r31.
- **A1/09/40** (`0800A972–0800A9B4`): loop block 0..5 gọi `080098EC(4,r4,0x1F)`
  (resend r31 các block 0..5), không sửa payload r31.
- **Bulk** `080089E0`: gửi `04/b/0x00..0x23` cho 10×36 record, trong đó có r31;
  không mask/không test r31.

### 4.4 Không có consumer nào cho các byte khác của r31

- Trong toàn listing, các xref **fixed-offset** tới r31 chỉ là `+0xFA` (`r31+2`)
  tại các địa chỉ đã nêu (`0800AB7A/AB88/AC2E/AC86/ADAC/B04A/B342/B346`).
- Không có instruction nào đọc/so/tách bit `B+0xF8` (`r31+0`), `B+0xF9` (`+1`),
  `B+0xFC..0xFF` (`+4..+7`). Các truy cập tới các byte này chỉ thông qua vòng copy
  generic (USB block read/write, template/EEPROM load, serializer USART2).
- Vì vậy mọi khẳng định "mute", "phase", "enable", "loại record" cho `+0/+6/+7`
  **không thể chứng minh từ firmware MCU**; chỉ suy luận từ dữ liệu export/template
  và quan sát âm thanh.

---

## 5. Đối chiếu hành vi thực tế (mode 02 / mode 04)

### 5.1 Mode 04: r31 giống hệt nhau, vì sao output khác nhau?

Mode 04 có `r31 = 01 00 58 02 00 00 00 06` cho cả 10 block: mọi output đều
`r31[0]=1` (enabled/active) và cùng mức 600. Do đó **r31 không phân biệt được
output nào phát** trong mode 04. Sự khác nhau phải đến từ trường khác:

- `r33` mode 04: H1..H4 one-hot lane 0..3, H5..H9 all-lane, H10 lane5. Nếu nguồn
  đang phát là cặp lane {0,1} (theo quan sát âm thanh lịch sử), dự đoán phát:
  H1 (lane0), H2(lane1), H5..H9 (all-lane có lane0/1) — đúng H1,H2,H5,H6,H7,H8,H9;
  H3(lane2), H4(lane3), H10(lane5) không có lane 0/1 → im. H3/H4/H10 vẫn
  `r31[0]=1` nhưng im vì routing r33 không nối (r33=0 ở lane kích hoạt).
- `r35` dạng A/B cũng khác ở H9/H10 mode02, mode04 H9 d=0; H9 mode04 được dự đoán
  phát nhưng người dùng để "?" — chưa xác minh.
- Kết luận logic: nếu `r31[0]=1` là enable/active thì nó **không thay thế routing**:
  output được "enable" nhưng không có lane nguồn nào được nối (`r33` không chứa lane
  đang phát) thì vẫn im. Điều này giống cờ enable/khuếch đại kênh nằm sau khâu mix:
  enable chỉ là điều kiện cần, routing r33 là điều kiện nguồn vào.

### 5.2 Mode 02: r31[0] phân biệt H3 với H1/H2/H4

Mode 02: H1..H4 có **cùng** r33 lanes 4..7 và cùng r35 dạng A. Nếu chỉ dùng r33/r35
thì H1..H4 phải cùng phát hoặc cùng im. Quan sát lịch sử: **chỉ H3 phát**; H3 là
block duy nhất trong H1..H4 có `r31[0]=1` (H1/H2/H4 có `r31[0]=0`). Các block khác
có `r31[0]=1` (H5,H7,H8,H9) nhưng r33 không nối lane đang phát nên im; H10 có r33
all-lane nhưng `r31[0]=0` và r35 dạng B.

⇒ Mô hình nhất quán cho cả hai mode (fit 2 điểm, **unverified (data-based)**):

```
audible(block) ≈ (r31[0] == 1)                      # enable/active candidate
               AND (r33 có lane nguồn đang phát)
               AND (r35 dạng A / không bị loại bởi điều kiện khác)
```

Mode 04 mọi `r31[0]=1` nên chỉ còn điều kiện routing; mode 02 `r31[0]` tách H3 khỏi
H1/H2/H4. Mô hình khớp 10/10 mode 02 và 9/10 mode 04 (H9 còn treo). Cảnh báo: chỉ có
2 điểm dữ liệu; cần thêm mode/test H9 để xác nhận nhân quả.

### 5.3 H1 mode 02 có `r31[6]=1`: mute hay phase?

- H1 mode 02: `r31 = 00 00 58 02 00 00 01 06` ⇒ `[0]=0`, `[6]=1`. H1 off.
- H1 off đã được giải thích bởi `[0]=0` (cùng logic H2/H4 có `[0]=0` và cũng off
  dù cùng r33/r35). Do đó **`[6]=1` không cần thiết để giải thích H1 off**.
- Nếu `[6]=1` là mute (1=muted) thì khớp nhưng chỉ là dư thừa (đã off vì `[0]=0`).
- Nếu `[6]=1` là phase (1=đảo pha 180°) thì **không hề mâu thuẫn**: H1 đã bị tắt bởi
  `[0]=0` nên không có âm thanh để nghe đảo pha; dữ liệu không có block nào
  `[0]=1` đồng thời `[6]=1` để quan sát pha. Vì vậy câu "phase thì không giải thích
  được" là không đúng về logic — phase là ứng viên ngang hàng với mute.
- Nếu `[6]=1` là solo (1=solo) thì càng ít khớp: khi H1 solo, H3 (`r31[0]=1`) không
  nên phát, nhưng thực tế H3 phát; nên solo ít nhất quán hơn.
- **Kết luận: chưa có bằng chứng firmware hay đủ biến thiên dữ liệu để chọn mute vs
  phase cho `[6]`.** Cần một sửa đổi app/peer tạo block `[0]=1,[6]=1` và đo pha/mức
  (không nằm trong phạm vi tĩnh này) mới kết luận được.

---

## 6. Trả lời trực tiếp các câu hỏi

### 6.1 Volume/gain per output được lưu/điều khiển thế nào?

- **Lưu:** `u16 LE` tại `B(i)+0xFA` (`r31+2..+3`), mặc định/template `0x0258=600`.
  Lưu trong RAM Bank 04 (`0x20000DA6 + i*0x128 + 0xFA`), flush ra EEPROM slot s tại
  `0x9A0 + s*0x1120 + i*0x128 + 0xFA` (slot 0: `0x0A98 + i*0x128`), đọc lại khi chọn
  preset/startup; template factory ở `0x0800C58E + i*0x128 + 0xFA` = `58 02`.
- **Điều khiển từ panel UART1:**
  - Đặt trực tiếp: A1 sub `0x04` (blocks 4&5 cùng lúc) hoặc sub `0x0B..0x12`
    (blocks 0..7); giá trị `frame[3] * 10`; **không clamp** (0..2550 về lý thuyết).
  - Tăng/giảm: A1 sub `0x13..0x22`; `±1`; **clamp 0..600**; chỉ đúng hai block
    hợp lệ 8/9 (sub `0x13..0x16`), các sub cao hơn tràn khỏi Bank 04 (bug).
  - Đọc: A2 sub `0x04` (block4, trả u16/10), A2 sub `0x0B..0x12` (block0..7,
    trả low byte `u16/10`).
- **Điều khiển từ USB:** ghi record 0x1F (`A1 04 block 1F`, N=8) raw 8 byte; có thể
  sửa byte 2..3 trực tiếp (và cả byte khác, không clamp/validate). Đường USB này là
  đường duy nhất sửa được các byte +0/+1/+4/+5/+6/+7 (router app/PC); panel UART1
  không có lệnh cho các byte đó.
- **Ra peer DSP:** serializer `080098EC` gửi nguyên 8 byte trong frame group 04/block/31
  qua USART2; không ×10/÷10, không clamp. Peer DSP (không có firmware) là nơi diễn
  giải thành volume/gain thực tế.
- **Công thức/đơn vị:**
  - Encode verified: `stored_u16 = panel_value * 10`; `panel_value = floor(stored_u16/10)`.
  - Dải làm việc của panel/nút: `raw ∈ [0, 600]` ⇔ panel `[0, 60]` (bước raw = 0.1 đơn
    vị panel; bước panel = 1).
  - Không phải 0.5 dB (×10 tạo bước 0.1); nếu là dB thì raw 600 = `60.0 dB`
    (hoặc `-60.0 dB` nếu field là attenuation/0 dB tại 600) — **unverified (peer)**.
    Không đủ bằng chứng để khẳng định dB hay %, và không có consumer MCU nào đổi sang dB.
- **Phân biệt với EQ band gain:** records `r00..r30` cũng có `u16` ở `+2` với giá
  trị template 600 (min/max runtime 485..720), nhưng đó là gain từng band EQ và
  **không** đi qua phép ×10/÷10 của r31 (đã ghi trong `inspector-results/export-01-report-vi.txt`).
  Trùng số 600 là quan sát, không chứng minh cùng thang đo.

### 6.2 Gain/volume toàn cục (không phải r31) — nếu câu hỏi muốn "gain"

- Tham số global `G1` ở `0x200019E0` (8 byte, gửi qua USART2 `09/1`): word `u16 LE`
  `[0:2]` mặc định 60, trần 66 (`0x42`) trên nhánh tăng panel (`0800B4E4`), đặt trực
  tiếp panel (`0800B2B8`, byte 0..255 không clamp), USB `A1/09/05` raw, EEPROM
  `0x0398`, serializer `0800999C–080099B8` (chỉ ép byte0=0 trên USART2 khi gate
  `G1+6=0`). Là ứng viên **master/global volume**; **không có code nào copy G1 sang
  r31+2**, hai đường độc lập. Tên "master/volume/gain" và đơn vị **unverified (peer)**.
- Không tìm thấy "gain per output" riêng biệt ngoài `r31+2`; nếu "gain" là hệ số
  khuếch đại của output thì `r31+2` là ứng viên duy nhất trong record, còn `r00..r30+2`
  là gain từng band EQ.

### 6.3 Enable / mute / phase được lưu/điều khiển thế nào?

- **Enable (đề xuất): `r31[0]`**, `1=on/active`, `0=off`. Không được MCU xử lý; app/PC
  ghi qua USB A1 04 record 0x1F (raw), template factory đặt 1. Peer DSP phải đọc byte
  này để bật/tắt kênh (**unverified (peer)**). Panel UART1 không có lệnh đổi byte này.
- **Mute (đề xuất yếu): `r31[6]`** (chỉ H1 mode02=1); chưa phân biệt được với phase.
  Không có consumer MCU; chỉ USB generic/app/template ghi.
- **Phase:** không có trường nào được chứng minh. Ứng viên duy nhất: `r31[6]` (0/1)
  hoặc `r31[4:6]` (u16 hiện luôn 0). Không đủ bằng chứng; cần firmware peer hoặc thử
  nghiệm có kiểm soát để xác định.
- **Solo:** không thấy trường solo nào trong r31 từ dữ liệu; nếu `[6]` là solo thì
  mâu thuẫn với quan sát H3 phát khi H1 `[6]=1` (nếu H1 được coi là solo).

### 6.4 `r31[7] = 0x06` là const hay bitfield? `[1]`, `[4]`, `[5]`?

- `[7]=0x06`: **hằng số** trong 30 mẫu + template; không gặp giá trị khác. Là
  bitfield (0x06 = bit1|bit2) hay enum/type/version đều **unverified**; chỉ biết
  firmware không đọc/tách bit. Không nên dùng làm cờ điều khiển.
- `[1]`, `[4]`, `[5]`: luôn 0 trong mọi mẫu; không có consumer. Có thể là phần
  high byte/đệm của trường 16-bit (`[0:2]`, `[4:6]`) hoặc trường dự phòng. Không
  đủ căn cứ gán nghĩa (đặc biệt `[4:6]` có thể là delay/phase nhưng luôn 0).

---

## 7. Cảnh báo / giới hạn static

1. Không có firmware peer DSP trong `flash_64k.bin`. Mọi tên gọi "volume/gain/mute/
   phase/enable" của các byte opaque (nhất là `[0]`, `[6]`) chỉ là **suy luận dữ
   liệu**, không phải hành vi đã xác minh phía DSP.
2. Bằng chứng hành vi mode 02/04 chỉ có 2 điểm dữ liệu; H9 mode 04 chưa xác minh
   ("có tiếng" theo mô hình nhưng người dùng để `?`). Mô hình `audible ≈ r31[0] ∧ r33
   ∧ r35` cần test thêm mode 00/01/03/05 / output H9 để chứng minh nhân quả.
3. Bug tĩnh nhánh UART1 ± r31+2: sub `0x17..0x22` → block 10..23 vượt khỏi Bank 04;
   **không dùng**. Nhánh đặt trực tiếp sub `0x04`/`0x0B..0x12` không clamp 600 nên
   có thể lưu >600 (vi phạm miền làm việc của nút ±); đường USB cũng không validate.
4. Bank 03 (5 block × 288 byte, 36 record) có layout khác và runtime toàn 0; template
   bank 03 tại offset tương ứng có `[6:8]` lưu 600 (ví dụ `00 00 01 01 00 00 58 02`),
   **không được áp layout r31 của Bank 04 sang Bank 03**.
5. Báo cáo này chỉ đọc file local; không ghi/không gửi lệnh USB/UART; các ví dụ địa
   chỉ/VA để tái lập đều yêu cầu xem `verified-run/evidence/listing.tsv` và decompiled.

---

## 8. Phụ lục: script đối chiếu offline đã chạy

Các script chỉ đọc file local, không truy cập thiết bị:

- `r31_dump.py`: dump r31 cho mode02 / mode04 / template flash / backup manifest,
  so sánh export-01 vs backup (10/10 block giống nhau), dump record r00..r36 block0.
- `r31_literals.py`: đọc literal pool (`0x20000DA6`, `0x200007D2`, `0x200019D8`,
  `0x20000238`, ...) từ `flash_64k.bin` để xác nhận base/destination của các `strh`.
- `r31_tbb.py`: giải mã bảng TBB A1 (`0800B1CC`) và A2 (`0800AE0A`) để xác nhận
  mapping subcommand → target.
- `r31_bank03.py`, `r31_bank03b.py`: kiểm tra template Bank 03 (chỉ để chứng minh
  layout khác Bank 04, không dùng chung kết luận r31).
