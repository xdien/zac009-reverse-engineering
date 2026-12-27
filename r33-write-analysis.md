# ZAC-009 — Cơ chế ghi routing matrix r33 (block offset 0x108)

Phạm vi: phân tích tĩnh trên `input/flash_64k.bin` (SHA-256 `97a5085c…b2386`),
`verified-run/evidence/listing.tsv` (SHA-256 `1deaab52…6819`) và
`verified-run/evidence/decompiled/*.c`. Không gửi lệnh USB, không factory reset,
không flash. Mọi phát biểu dưới đây là static; phần nào là suy luận ngữ nghĩa đều
được đánh dấu **unverified**.

Quy ước frame USB (theo `report/protocol.md` + listing `080097DC–0800981C`):

| Offset | Ý nghĩa |
|---|---|
| 0–3 | `77 77 77 EE` |
| 4 | Type: `A1` write/control, `A2` query/operation |
| 5 | Logical address (firmware so với `*0x20000227`, mặc định `01`) |
| 6 | **slot** (0 = preset đang chạy / live; 1..6 = preset slot; >6 bị chuẩn hoá về 0) |
| 7 | group (`03`, `04`, `09`, …) |
| 8 | index / opcode (với group `04` = block 0..9) |
| 9 | selector / record (với A1 group `04` = record index) |
| 10–11 | echo 2 byte (byte 10 với A1 được handler đọc thành cờ phụ, xem §5) |
| 12–13 | length N (uint16 LE) |
| 14…13+N | payload |
| 14+N | XOR của các byte `[4, 14+N)` |
| 15+N | `AA` |

---

## USB Command để ghi r33

### Command ID

**`A1 04 <block> <0x21>` với slot = 0, N = 8, payload = 8 byte r33.**
Đây không phải một command "riêng cho r33" — firmware không có khái niệm tên record;
nó là **command ghi record bất kỳ** trong block 04 của preset đang chạy (slot 0), với:

| Byte | Field | Giá trị | Ghi chú |
|---|---|---|---|
| 4 | type | `A1` | write/control |
| 5 | addr | `01` | logical address hiện hành (suy từ G0/EEPROM 0x14; client đang dùng 01) |
| 6 | slot | `00` | 0 = live RAM + apply ngay; 1..6 = ghi EEPROM preset slot (không apply) |
| 7 | group | `04` | bank 04 (10 block × 296 byte) |
| 8 | block | `00..09` | H1..H10 (logical, mapping ra jack vật lý **unverified**) |
| 9 | record | `21` | 0x21 = 33 = r33 (offset 0x108 = 33×8) |
| 10 | echo/flag | `00` | handler đọc làm `param_6`; `01` chỉ bọc cờ `0x200001C1` quanh lệnh gửi USART2 |
| 11 | echo | `00` | echo lại trong reply |
| 12–13 | N | `08 00` | **phải đúng 8**; N≥9 chuyển sang nhánh "gửi lại cả 36 record" |
| 14–21 | payload | 8 byte r33 | mỗi byte 0..255, firmware không kiểm tra/không clamp |
| 22 | XOR | — | XOR byte 4..21 |
| 23 | AA | `AA` | terminator |

Vì N+16 = 24 < 64 nên toàn frame nằm trong **1 HID report 64 byte**, phần còn lại
zero-pad.

### Payload format

- Ghi **từng phần** theo đơn vị record 8 byte: RAM đích =
  `0x20000DA6 + block*0x128 + record*8`, copy đúng `N` byte từ `frame[14…]`.
- **Không có lệnh ghi đè 296 byte vào live RAM trong một lần** ngoài việc lạm dụng
  cùng command này với `record=0, N=296` (listing `0800A3F4–0800A410` không giới
  hạn N theo record; N≥9 → gửi cả 36 record). Đường này **unverified trên thiết bị**
  và có rủi ro tràn RAM/EEPROM (xem §Cảnh báo) — **không dùng**.
- Nhánh `slot=1..6` (`0800A372–0800A398`) bỏ qua record/length, luôn ghi cố định
  `0x128` byte từ payload vào EEPROM tại
  `slot*0x1120 + block*0x128 + 0x9A0`, delay 5, ACK; **không** đụng RAM, **không**
  gửi DSP. Không dùng cho mục tiêu "ghi r33 + apply" (và không phải slot 0).

### Byte offsets liên quan

| Thứ | Giá trị |
|---|---|
| record index r33 | 33 (0x21) |
| offset trong block | 0x108 (33×8) |
| offset trong block: r36 (trailer, không gửi DSP) | 0x120 |
| RAM block 04 base | `0x20000DA6` (literal `0x08008450`) |
| RAM r33 của block b | `0x20000DA6 + b*0x128 + 0x108` |
| EEPROM slot 0 block b | `0x9A0 + b*0x128` (0x400 + 0x5A0 + b×0x128) |
| EEPROM r33 slot 0 block b | `0x9A0 + b*0x128 + 0x108` |
| EEPROM slot s block b | `0x9A0 + s*0x1120 + b*0x128` |
| Flash template block b | `0x0800C58E + b*0x128` (con trỏ `0x08008454..0x08008478`) |

### Example frame

Ghi r33 của H1 (block 0) = `64 00 00 00 00 00 00 00` (giá trị mode 04 hiện tại):

```
77 77 77 ee a1 01 00 04 00 21 00 00 08 00 64 00 00 00 00 00 00 00 e9 aa
```

(XOR = `E9`, đã kiểm bằng script `verify_r33_data.py`.)

Khung đọc block để backup (đã dùng trong `python-zac009`):

```
77 77 77 ee a2 01 00 04 <block> 77 00 00 00 00 <XOR> aa
```

Reply đọc block: type `53`, payload 296 byte; reply ghi (A1) là ACK type `51`,
length 0. Lưu ý `0800982C` tạo XOR reply trên `[4,14+N)` và padding 64 byte; một số
nhánh lỗi trả `52` trước khi copy echo nên client phải kiểm `type` trước khi so echo.

Các trường hợp lỗi/không phản hồi (static):
- Address byte (frame[5]) không khớp → parser bỏ frame, không reply
  (`08007E4C–08007E56`).
- XOR/AA sai → reply `52` (nhánh `080097CA–080097D6`).
- `group 04` A1: `slot` được clamp `>6 → 0` tại `0800A1AE–0800A1B2`; `block > 10`
  bị loại ở `0800A368` (bug: cho phép cả 10); `record > 0x24` bị loại ở
  `0800A36E–0800A370`.

---

## Cơ chế chọn channel/record

### Đường gọi

```
USB EP1 OUT → app_usb_ep1_out 0x08006198 → app_feed_protocol_byte 0x08007D78
  → app_dispatch_completed_frame 0x080097A4
      type 0xA1 → app_a1_dispatch 0x0800A1A0   (r0=frame[6] slot, r1=frame[7] group,
                                                r2=frame[8] index, r3=frame[9] sel/rec,
                                                [sp]=N, [sp+4]=frame[10])
      type 0xA2 → app_a2_dispatch 0x0800802C   (cùng 4 thanh ghi, bỏ N)
```

`080097A4` copy frame[5..11] từ RX sang TX buffer trước khi dispatch
(`080097DA–080097F8`), nên reply echo 7 byte header của request.

### RAM offset calculation

- Lấy từ `DAT_08008450` = `0x20000DA6` (`app_a1_dispatch` literal `0x08008450`).
- Listing `0800A372–0800A376`:
  `r12 = block*5; r11 = r12 + block*32 = block*37 (=block*0x25)`;
  `0800A3F8`: `dst = 0x20000DA6 + (block*0x25)*8 + rec*8`.
- Ví dụ block 0 rec 0x21: `0x20000DA6 + 0x108 = 0x20000EAE`.
- Cả bank 04 chiếm `10 * 0x128 = 0xB90`: `[0x20000DA6, 0x20001936)`.
  `0x20001936` là bảng tên 15 byte/slot (`DAT_080084A0`); vì vậy `block=10` (được
  A1 cho phép do `cmp r6,#0xa`) ghi đè sang bảng tên — **bug firmware, không dùng**.

### EEPROM offset calculation

- Slot s (0..6): base = `0x400 + s*0x1120` (`FUN_080073F8` mở đầu, `0x2000023C`).
- 10 block bank 04 nằm tại `base + 0x5A0 + b*0x128`:
  bảng địa chỉ trong `FUN_080073F8` (`0800A1...` decompiled lines 43–205):
  `+0x5A0, +0x6C8, +0x7F0, +0x918, +0xA40, +0xB68, +0xC90, +0xDB8, +0xEE0, +0x1008`.
- Công thức gọn: `addr = s*0x1120 + 0x9A0 + b*0x128`; slot 0 = `0x9A0 + b*0x128`
  (đúng với `0800A382` của A1 và `0800826A` của A2).
- EEPROM ghi/đọc qua I2C bit-bang: `FUN_080067E0` (write, device 0xA0) /
  `FUN_080069A0` (read, 0xA0 rồi 0xA1, địa chỉ 16-bit big-endian), bọc bởi
  `FUN_08006B48` (paged write, cắt theo biên 64 byte, chèn `FUN_0800C194(10)`
  delay giữa các page).
- Bank 03 (5 block × 0x120) nằm trước bank 04, kết thúc đúng `0x20000806 + 5*0x120
  = 0x20000DA6` (theo `python-zac009/EVIDENCE.md`). Không liên quan r33.

### Record index mapping

- Block 296 byte = **37 record × 8 byte** (r00…r36).
- r33 = record 33 = `0x21`, byte offset `0x108`; r34 = `0x110`; r35 = `0x118`;
  r36 = `0x120` (stored, **không gửi** trong bulk 36 record; A1 ghi rec 0x24 thì
  `0800A412–0800A414` bỏ qua gửi + không đánh dirty bit → không được persist).
- "output index" của script = block index 0..9 (H1..H10). Mapping ra nhãn
  connector/kênh vật lý **unverified** (chỉ có thứ tự export).
- Serializer USART2 `080098EC` trường `param_2` = block, `param_3` = record; đọc
  8 byte `0x20000DA6 + param_2*0x128 + param_3*8` (`08009986–0800999A`).

---

## Range giá trị routing

### Valid values

- Dữ liệu quan sát (3 nguồn, kiểm bằng `verify_r33_data.py`):
  `python-zac009/export-01/bank-04.bin` (mode 02), `/tmp/preset-mode4/bank-04.bin`
  (mode 04), và flash template `0x0800C58E + i*0x128`:
  **chỉ có `0x00` và `0x64`** trong r33 của cả 30 block (10×3). Tập giá trị byte
  distinct = `{0, 100}`.
- `0x32` (50) **không** xuất hiện trong r33 ở bất kỳ export/template nào hiện có;
  nếu thấy `0x32` trong "routing" thì nên kiểm lại offset/record hoặc đó là giá trị
  do lệnh/ngữ cảnh khác sinh ra. Ghi chú: `0x32` xuất hiện nhiều nơi khác trong
  firmware (default G0[G1] byte `0x200019D8+0xd = 0x32` tại `08006BC4`, hằng số
  delay/so sánh…) — dễ gây nhầm.

### Validation logic

- **Không có validation nào cho r33 ở MCU** (static, high): payload A1 04 được copy
  nguyên byte (`0800A402–0800A410`) vào RAM, gửi nguyên byte ra USART2
  (`080098EC` không biến đổi dữ liệu cho param_1=4), ghi nguyên byte xuống EEPROM
  (`080073F8` copy `0x128` byte). Không có so sánh `0x00/0x32/0x64`, không clamp,
  không bảng lookup cho record 33 (grep `#0x108` trong listing = 0 hit; grep
  `0x64`/`0x32` không có nhánh nào gắn với record 33).
- Validation duy nhất trong vùng preset là **r31** (level/control): u16 tại
  `block+0xFA` được kẹp `0..600` ở nhánh UART1 `FUN_0800AAA4`
  (`0800AB58–0800AB92`, `0800AC28–0800AC32`) và ×10/÷10 khi hiển thị. Đây không
  phải r33.
- Firmware chỉ giới hạn **index**: block 0..10 (bug), record 0..36; N bị dùng trực
  tiếp làm số byte copy (`cmp r0,r4`, `0800A40E`) — không giới hạn theo record.

### Interpretation

- 8 lane per output, map tới nguồn/ma trận trộn (L/R/sub…): phù hợp quan sát
  mode 04 (H1..H4 one-hot lane 0..3; H5..H9 all-lane; H10 lane5). Việc gán
  lane→nguồn (L/R/sub) và ngữ nghĩa weight/% là **unverified**; firmware peer DSP
  không có trong dump.
- `0x64 = 100` có thể là 100% / on; `0x00` = off. Nếu DSP hiểu byte là phần trăm
  0..100 thì `0x32 = 50%` là hợp lý, nhưng chưa có bằng chứng firmware/capture;
  khả năng khác: byte là hệ số gain thô (linear/table) hoặc bitmask-enable mở rộng.
- Cảnh báo thực nghiệm: mode 02 không giải thích được chỉ bằng r33 (xem
  `preset-analysis.md` §5.2–5.3); ngoài r33 còn `r31[0]`, `r35` dạng A/B, `r34[0]`
  tương quan với output nghe được. Ghi r33 một mình **có thể không đủ** để bật/tắt
  output.

---

## USART2 communication

### Message format (record frame, 24 byte)

`FUN_080098EC` (`app_build_5A_uart_frame`, 0x40004400 = USART2) dựng:

| Offset | Giá trị | Ý nghĩa (theo tham số) |
|---|---|---|
| 0–3 | `5A 5A 5A EE` | sync USART2 |
| 4 | `51` | type cố định |
| 5 | `01` | cố định |
| 6 | `03` | cố định |
| 7 | `param_1` | group: `04` = preset record, `09` = global setting (G0/G1/G2) |
| 8 | `param_2` | block (với 04) / sub-index (với 09) |
| 9 | `param_3` | record (với 04) / slot 0..2 của G (với 09) |
| 10 | `*0x200001C1` | cờ phiên/busy: 1 khi đang bulk-push (`080089E0`) hoặc khi `frame[10]==1` (`0800A4A4`); ngoài ra thường 0 |
| 11 | `08` | số byte dữ liệu = 8 |
| 12–19 | 8 byte | **r33 verbatim** cho group 04; Gx 8 byte cho group 09 |
| 20 | `param_2` | lặp block |
| 21 | `param_3` | lặp record |
| 22 | XOR | XOR tất cả byte 4..21 (`0x51^0x01^0x03^…`, tức `0x53^param_1^byte10^08^data…`) |
| 23 | `AA` | terminator |

Với group `09`: dữ liệu lấy từ `0x200019D8 + 8*param_3` (G0/G1/G2, mỗi cái 8 byte;
G0 = `0x200019D8`, G1 = `0x200019E0`, G2 = `0x200019E8`). Nếu `param_3==1` và
G1[6] (`0x200019E6`) == 0 thì byte 0 của data bị ép 0; `param_3==0` mirror byte G0[0]
sang `0x200001D7`.

Với group `04`: 8 byte đọc từ `0x20000DA6 + block*0x128 + record*8`, không đổi.

Reply của peer (chiều DSP→MCU): USART2 RX ISR `08009C30` (vector 54) chỉ nhận dạng
một khung trạng thái 17 byte sau sync `0x7F`/kết thúc `0x5A`
(`08009C58–08009CA2`), copy byte status vào `0x20000802` và set/clear bit 1 của
G0[2] (`0x200019DA`) theo `status & 0x30`. **Không tìm thấy ACK/checksum
request–response cho từng frame 5A trong MCU** — không có cơ chế NACK/retry có đối
tượng tương ứng. (Không loại trừ peer có ACK riêng; RX ISR không xử lý nó.)

### Timing

- `FUN_08009A4C` ghi từng byte vào USART2 DR (`0x40004404`) rồi poll cờ TC 0x40;
  `FUN_08009A90` (USART1) có thêm 100×10 vòng delay; `FUN_0800614E(n)` là busy-wait
  `n × 10000` vòng (đơn vị thời gian thực **unverified**, phụ thuộc clock).
- Ghi 1 record qua A1 slot 0 (N≤8): gọi `080098EC` **một lần ngay** sau khi copy RAM
  (`0800A46C`/`0800A4B0`), không chèn delay; sau đó ngay lập tức reply ACK 0x51.
- Sau đó vòng main `0800C1EC` có thể **gửi lại định kỳ** cùng record: mỗi vòng
  tăng `0x200001F6`; khi >3 (`0800C2D2`) và `0x2000000E==0` → gọi
  `080098EC(4, *0x200001E5, *0x200001E6)` (`0800C2DE–0800C2EA`), reset bộ đếm
  `0x200001F6=0`, rồi ghi 1 vào `0x200001D9` — byte này **write-only, không có
  reader**, không phải điều kiện gửi. Triplet `E4/E5/E6` không bị xoá sau khi gửi,
  nên resend lặp lại ~mỗi 4 vòng main cho đến khi có lệnh ghi khác thay triplet.
  Vì vậy số frame thực tế phụ thuộc nhịp main loop (**INFERRED**), không được
  khẳng định cố định "2 frame".
- Ghi N≥9 (hoặc gọi apply): vòng 36 record, mỗi record gọi `080098EC` rồi
  `FUN_0800614E(2)` (`0800A430–0800A436`).
- Bulk full push `080089E0` (khi startup `08008F30` / chọn preset `08007370`):
  `09/0/1` + delay 5; `09/0/0` + delay 5; 10 block × 36 record (04/b/r) + delay 10
  mỗi record; khôi phục G1[6]; `09/0/1` + delay 10; tổng 364 frame.

### Checksum

- USART2: XOR 8-bit trên byte 4..21, cộng `AA` (offset 22–23).
- USB: XOR 8-bit trên `[4, 14+N)`, cộng `AA`. Không phải CRC/authentication.

---

## Ghi RAM vs EEPROM vs apply DSP

### Flow A1 04 slot=0, record=0x21, N=8 (đường đúng để ghi r33)

```
USB RX frame (A1 04 b 21, N=8, data)
  │
  ├─ 0800A3B2..0800A3F0  (normalize, chỉ khi cần)
  │     nếu *0x2000022F (active slot) != 0 HOẶC FUN_08007C34(0)==0:
  │        *0x2000022F = 0;  EEPROM 0x10 <- 0        (FUN_08006B48)
  │        copy 6 byte từ 0x2000015E+0x4E vào 0x20001936, zero tới 15
  │        EEPROM 0x80.. <- 0x20001936 (15 byte)     (reset tên preset slot 0)
  ├─ RAM copy (0800A402..0800A410):
  │     memcpy(0x20000DA6 + b*0x128 + 0x108, frame+14, 8)
  ├─ record != 0x24 ⇒ gửi apply (0800A460..0800A4B2):
  │     nếu frame[10]==1: set *0x200001C1=1
  │     FUN_080098EC(4, b, 0x21)   → 24 byte USART2 (DSP nhận r33 mới ngay)
  │     (nếu frame[10]==1: clear *0x200001C1)
  ├─ bookkeeping (0800A470..0800A4A2):
  │     *0x20000200 = 0            (flush EEPROM kiểu full-block)
  │     *0x200001D8 = 1            (pending flush)
  │     *0x200001F4 = 0            (reset bộ đếm flush)
  │     *0x20000238 |= 0x20<<b     (dirty mask block b)
  │     *0x200001D9 = 1            (write-only completion flag; no reader)
  │     *0x200001F6 = 0
  │     *0x200001E4 = 4; *0x200001E5 = b; *0x200001E6 = 0x21
  └─ ACK: tx[4]=0x51, len=0, FUN_0800982C reply 16 byte (+pad 64)

Vòng main (0800C1EC), mỗi vòng:
  ├─ nếu *0x200001D8 == 1: *0x200001F4++; khi >0x14:
  │     FUN_080073F8(0, 0)   ← flush dirty blocks RAM→EEPROM slot 0
  │       với mỗi bit 0x20<<b trong *0x20000238:
  │          vì *0x20000200==0 → FUN_08006B48(0x9A0 + b*0x128,
  │                0x20000DA6 + b*0x128, 0x128)   (paged I2C write)
  │       cuối hàm: *0x20000238 = 0
  │     *0x200001F4=0; *0x200001D8=0
  └─ mỗi vòng: *0x200001F6++ (không đọc 1D9); khi >3 && *0x2000000E==0:
        FUN_080098EC(4, *0x200001E5, *0x200001E6)  (gửi lại; triplet còn)
        *0x200001F6 = 0; *0x200001D9 = 1 (write-only)
```

Thứ tự thực tế: **RAM → gửi DSP (ngay) → đánh dirty/flags → ACK cục bộ →
(async) gửi DSP định kỳ → (async) flush EEPROM**. Không có "apply" riêng cho record vì ghi
record đã gửi ngay. Không có dirty flag dạng đọc được qua USB; cờ nằm trong RAM MCU.

### Các đường khác (để phân biệt)

| Lệnh | Tác động | Bằng chứng (listing) |
|---|---|---|
| `A1 04 b 21` slot 0, N=8 | RAM r33 + USART2 04/b/33 + dirty mask + deferred resend; EEPROM flush async | 0800A368–0800A4B2, 0800C280–0800C2F2 |
| `A1 04 b r` slot 0, N≥9 | copy N byte từ `b*0x128 + r*8` vào RAM rồi gửi **cả 36 record** (delay 2/rec); nếu r=0,N=296 → ghi cả block live (unverified thực tế, không khuyến nghị) | 0800A3F4–0800A410, 0800A422–0800A456 |
| `A1 04 b r` slot 0, r=0x24 | chỉ ghi RAM r36; **không** gửi, **không** set dirty bit | 0800A412–0800A414, 0800A36A–0800A3A2 |
| `A1 04 b ...` slot s (1..6) | ghi 296 byte payload vào EEPROM slot s: `s*0x1120 + b*0x128 + 0x9A0`; delay 5; ACK. Không RAM, không DSP | 0800A372–0800A3A0 |
| `A2 04 b 77` slot 0 | đọc 296 byte live RAM → reply 0x53; thuần đọc | 080081FC–08008244, 08008320–08008328 |
| `A2 04 b 77` slot 1..6 | đọc 296 byte từ EEPROM slot s (hoặc template flash nếu slot chưa có tên hợp lệ) → reply; thuần đọc | 08008240–08008328 |
| `A2 04 b <sel≠77>` slot 0 | **apply block**: gửi lại 36 record 04/b/0..35 (delay 2) rồi reply block; không sửa RAM/EEPROM | 08008200, 080082EC, 08008414, 080084AC–080084F8 |
| `A2 04 b <sel≠77>` slot 1..6 (slot hợp lệ) | đọc như `77`, không side effect | 08008206–08008228 |
| `A2 04 b <sel≠77>` slot 1..6 (slot trống/tên không hợp lệ) | copy template flash → live RAM block b; nếu b==7 cập nhật bảng tên + EEPROM 0x80/0x10; ghi live RAM block b vào EEPROM slot 0 (`0x9A0+b*0x128`); active slot ← s (EEPROM 0x10); push 36 record | 08008286–08008328, 0800832C–0800840A, 0800841A–080084F8 |
| `A1 09 02` | G0 8 byte → EEPROM 0x390 + mode switch `0800A0C0` (PB9 + USART2 09/0); **không** đụng preset | 0800A57A–0800A62A (đã phân tích trước) |
| mode switch `0800A0C0` | gate G1[6], PB9 theo mode, USART2 09/r1, 09/r0; **không** đọc/ghi r33 | 0800A0C0–0800A154 |

### Dirty flags / "apply" riêng

- Không có lệnh "commit"/"apply" cho live RAM→EEPROM; việc flush tự động bởi main
  loop sau ~21 vòng (`0x200001F4 > 0x14`) hoặc ngay khi gọi `FUN_08007370` (chọn
  preset) — hàm này gọi `FUN_080073F8(0)` sau khi load/push.
- Có thể ghi RAM mà không ghi EEPROM **trong khoảng ngắn** trước khi main loop
  flush; không có cách nào chặn flush qua USB. (Static: mọi lần A1 slot 0 đều set
  dirty bit và `0x200001D8=1`.)
- `0x20000200/0x20000201`: cờ "chỉ flush 8 byte record `0x20000201` thay vì cả
  block" — A1 record path luôn set `0x20000200=0` (`0800A30A`/`0800A332`/
  `0800A446`/`0800A472`), nên flush do A1 là full-block. Các nhánh UART1
  (`0800AAA4`, ví dụ r31) set `1` + record index để chỉ ghi 8 byte.
- Cờ `0x200001C1` (byte 10 của frame USART2) chỉ phục vụ framing/busy, không phải
  dirty flag của preset.

### Cảnh báo bug/giới hạn firmware (quan trọng cho safety)

1. `block=10` được chấp nhận trên A1 (`0800A368 cmp r6,#0xa`) → RAM đích rơi vào
   0x20001936 (bảng tên 7×16 byte) và EEPROM rơi sang vùng slot kế tiếp. **Chỉ
   dùng block 0..9.**
2. N độ dài không bị chặn theo record (`0800A402–0800A40E`, `0800A3F4–0800A410`):
   N>8 ghi tràn sang record sau; N lớn tràn ra ngoài block/RAM; collector
   `08007D78` cũng không thấy bound cho payload trước khi copy. **Luôn N=8.**
3. A1 slot 0 khi active slot (`*0x2000022F`) ≠ 0 hoặc tên slot 0 không hợp lệ sẽ
   **reset active slot về 0 (EEPROM 0x10)** và **reset 15-byte tên preset 0 (EEPROM
   0x80)**. Nếu thiết bị đang chạy slot ≠0 hoặc tên preset bị đổi, lệnh ghi r33 sẽ
   ghi đè các metadata này. Hiện chưa xác minh active slot/name trên máy thật từ
   export (không có command đọc trực tiếp EEPROM 0x10/0x80).
4. Không có validation giá trị r33; nếu DSP thật sự hiểu 0..100 thì byte ngoài
   miền này là hành vi **unverified** (có thể rơi vào nhánh clipping hoặc underflow
   ở DSP).
5. A1 record path phát 2 frame USART2 (ngay + deferred) cho mỗi lần ghi; chưa đo
   thực tế liệu DSP chịu được 2 lần apply liên tiếp giống nhau hay không (static:
   không có ACK nên MCU không biết).

---

## Backup/verification/rollback

### Nguyên tắc

- Backup = đọc **toàn bộ bank 04 (10×296 byte)** qua `A2 04 b 77` slot 0 (thuần đọc)
  sau khi xác nhận version (`A2 09 04` → `MLPH-EV1.03`) như client hiện có.
  Lưu cả SHA-256 từng block + metadata (timestamp, version, G0 từ `A2 09 02`).
- Không có checksum nội tại trong block 296 byte (r36 = trailer 8 byte thường 0,
  không phải CRC; firmware copy verbatim). "Validate" vì vậy nghĩa là:
  (a) kiểm SHA/độ dài/format của backup, (b) kiểm r33 hiện tại đúng tập giá trị cho
  phép, (c) kiểm diff sau ghi chỉ nằm ở 0x108..0x10F, (d) kiểm ACK `51` + echo
  header, (e) đọc lại block và so byte-by-byte, (f) **không** reboot/flash.
- Diễn tập dry-run: `r33-write-test.py` chỉ build frame/validate bằng dữ liệu export
  offline, không mở `/dev/hidraw`, không gọi OS. Nó từ chối mọi ý định gửi khi
  chạy ở chế độ dry-run.

### Python code snippets (mô tả logic — hiện thực dry-run trong `r33-write-test.py`)

```python
R33_OFFSET = 0x108          # record 33, 8 byte
R33_RECORD = 0x21           # 33
BLOCK_SIZE = 0x128          # 296
BANK04_BLOCKS = 10
ALLOWED_R33 = {0x00, 0x64}  # strict; có thể nới thành set(range(101)) sau khi xác minh DSP

def read_r33(output_index):
    # output_index 0..9 == block index (H1..H10)
    block = read_block_a2(block=output_index, selector=0x77)   # 296 byte, reply 0x53
    if len(block) != BLOCK_SIZE: raise ProtocolError("short block")
    return block[R33_OFFSET:R33_OFFSET + 8], block

def write_r33(output_index, r33_bytes):
    # 1) guards
    if not 0 <= output_index <= 9: raise ValueError("block must be 0..9 (10 corrupts name table)")
    r33_bytes = bytes(r33_bytes)
    if len(r33_bytes) != 8: raise ValueError("must be exactly 8 bytes (N>=9 resends whole block)")
    if any(b not in ALLOWED_R33 for b in r33_bytes): raise ValueError("unexpected r33 value")
    # 2) frame: A1, addr, slot=0, group=4, block, record=0x21, echo=0,0, N=8, data, xor, AA
    frame = encode_frame(Frame(0xA1, addr, 0, 4, output_index, R33_RECORD, b'\0\0', r33_bytes))
    # 3) (chỉ khi được phép) gửi 1 report 64 byte; chờ reply
    #    yêu cầu reply: type 0x51, echo khớp frame[5:12], len=0, XOR/AA hợp lệ
    # 4) đọc lại block qua A2 04 <block> 77 và so:
    #    - block[0x108:0x110] == r33_bytes
    #    - các byte còn lại == backup (chỉ 8 byte thay đổi)
    return frame  # dry-run
```

### Safety checks (bắt buộc trước khi có lệnh gửi thật)

1. `output_index ∈ 0..9`; `record == 0x21`; `N == 8`; payload 8 byte.
2. `ALLOWED_R33`: mặc định chỉ `{0x00, 0x64}`; muốn thử `0x32` phải bật cờ
   `--allow-experimental` và ghi log rõ unverified.
3. Version check `A2 09 04` == `MLPH-EV1.03`; address == `0x01`; G0 backup qua
   `A2 09 02`.
4. Backup xong và verify SHA trước khi gửi bất kỳ frame ghi nào; so frame sau gửi
   với backup (diff phải đúng 8 byte tại 0x108).
5. ACK phải là `0x51` + echo đúng; nếu nhận `0x52`/timeout → dừng, không gửi tiếp.
6. Chờ ≥ 1 chu kỳ flush (main loop 21 vòng; chưa đo thời gian thật — khuyến nghị
   ≥ 0.5–1 s **unverified**, hoặc dùng `A2 04 <block> 0` để apply lại nếu cần) rồi
   đọc lại block để verify RAM. Không thể verify EEPROM slot 0 qua USB (không có
   lệnh đọc EEPROM 0x9A0 trực tiếp; chỉ đọc được RAM hoặc slot 1..6). Muốn chứng
   minh persistence cần chu kỳ nguồn — ngoài phạm vi và cần user đồng ý.
7. Không gửi quá nhiều lệnh liên tiếp: mỗi lệnh đã sinh 2 frame USART2 + 1 lần
   flush EEPROM 296 byte (~5 page × 64B, mỗi page có delay).

### Rollback strategy

- Chỉ ghi lại đúng record r33 đã đổi bằng cùng lệnh `A1 04 <block> 21` với 8 byte cũ
  từ backup; verify ACK + đọc lại block. Đây là rollback an toàn nhất (chỉ 8 byte,
  giữ nguyên mọi metadata).
- Nếu nhiều record bị đổi (không khuyến nghị với task này): lặp per-record theo
  backup; tuyệt đối không dùng `record=0, N=296` khi chưa test, và không dùng
  `slot=1..6` để "khôi phục slot 0" vì đường đó chỉ ghi EEPROM preset slot s, không
  đụng RAM/DSP và sẽ không tự kích hoạt.
- Backup cũng phải lưu `r33` gốc từng block và SHA toàn bank để `rollback` kiểm
  trước/sau.

### Giới hạn xe/thiết bị cần nhớ

- `preset-mode4/bank-04.bin` ban đầu không nằm trong workspace; bản mode 04 nguồn
  gốc ở `/tmp/preset-mode4/bank-04.bin` (SHA-256 `7f615bd0…1a0e`, khớp
  `preset-analysis.md`), đã được copy vào `preset-mode4/bank-04.bin` để
  `r33-write-test.py` chạy offline. Mode 02 export nằm tại
  `python-zac009/export-01/bank-04.bin` (SHA-256 `f11f8713…ad72`).
- Không có bằng chứng firmware MCU hiểu ngữ nghĩa lane/sub/L-R của r33; mọi kết
  luận "50% volume", "lane L/R/sub" đều **unverified** phía DSP peer (firmware
  peer không có trong `flash_64k.bin`).
