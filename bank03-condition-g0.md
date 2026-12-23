# ZAC-009 (MLPH-EV1.03) — Điều kiện `block == G0[0]` trong Bank 03

Chỉ tĩnh/offline. Nguồn: `input/flash_64k.bin` (`97a5085c…b2386`),
`verified-run/evidence/listing.tsv` (`1deaab52…6819`), decompiled
`0800a1a0.c`, `0800802c.c`, `080098ec.c`, `bank03-analysis.md`.
Quy ước: **verified (static)** / **unverified (data-based)** / **unverified (peer)**.

---

## 1. TL;DR

* `block == G0[0]` chỉ xuất hiện ở **đúng 2 chỗ** trong toàn firmware, đều nằm trong
  nhánh **group 03 (Bank 03)** — một ở handler USB **A2** (`080081A8`) và một ở
  **A1** (`0800A2D4`, nhánh `N ≥ 9`). Không còn chỗ nào khác đem `block` (byte 7/8
  của frame) so với `G0[0]` (`*0x200019D8`). **verified (static)** (`b3cond_scan.py`).
* Cả hai chỗ có cùng mục đích: sau khi xử lý 1 record/1 block Bank 03, nếu block vừa
  làm **trùng với mode hiện tại** `G0[0]`, thì **đẩy toàn bộ 35 record (0..0x22) của
  block đó** sang DSP qua `080098EC(3, G0[0], rec)`.
* Nhưng `080098EC` (**group 1, 2, 3**) **return ngay** (`080098FC–08009906`), không gửi
  byte nào. ⇒ nhánh này là **no-op lúc chạy** → điều kiện chỉ là **dấu vết code dùng
  chung / tính năng bị vô hiệu hóa ở lớp serializer**, không phải code đang hoạt động.
  **verified (static)**.
* Không có bằng chứng nào cho thấy G0[0] ("mode") dùng để chọn "kênh hiện tại" trong
  Bank 03; nhưng vì `block` hợp lệ 0..4 (A2) / 0..5 (A1) và mode là 0..5, việc so
  `block == mode` khớp với ý tưởng "Bank 03 chứa 1 block cho mỗi mode" trong họ sản
  phẩm CHS (DCP680 cũng có bank 288 byte gửi bằng group 3 — xem `dsp-schema-compare.md`).
  Ý nghĩa "block per mode" là **unverified (data-based/peer)**.

---

## 2. Hai vị trí (instruction-level)

### 2.1 A2 — `0800802C` (USB A2, group 3 = đọc/ghi Bank 03)

Vào nhánh group 3 tại `08008082`:

```
08008082  add.w r0, r4, r4, lsl #3        ; r0 = block * 9
08008086  ldr r1, [0x08008438]            ; 0x20000806 (Bank03 RAM)
08008088  mov.w r10, #0x120               ; block size = 288
0800808C  add.w r7, r1, r0, lsl #5        ; r7 = 0x20000806 + block*0x120
08008090  str r0, [sp, #4]                ; lưu block*9 (cho EEPROM)
```
(r4 = block = `frame[8]`? xem handler: A2 dispatch gọi `0800802C(slot=frame[7],
group=frame[4], block=frame[8], rec=frame[9], …)`; block là r4, rec là r3.)

* `08008092: cmp r3,#0x77` → phân biệt "read" (0x77) vs "write" (khác 0x77).
* Nhánh **write** (`080080C0..`) và **đọc EEPROM** (`0800809C–080080BE`) chép 288B
  giữa RAM `0x20000806+block*0x120`, EEPROM `0x400 + slot*0x1120 + block*0x120`, và
  template (`0x0800D23E` nếu block==0, `0x0800D11E` nếu block≠0 — `08008100–08008118`).
* **Điều kiện** (chỉ ở nhánh read có reply, khi `reply_len == 0x120`):
```
0800818E  ldrh r0,[r5,#0xc]        ; reply_len
08008190  cmp r0,r10               ; == 0x120 ?
08008192  bne 0x080081dc
08008194..080081a2  copy 288B live RAM -> reply buffer (0x200005A0)
080081A4  ldr r6,[0x08008448]      ; 0x200019D8 = G0
080081A6  ldrb r0,[r6,#0]          ; G0[0] (mode)
080081A8  cmp r0,r4                ; mode == block ?
080081AA  bne 0x080081d0
080081AC  ldr r7,[0x0800844c]      ; 0x200001C1 (gate)
080081AE  strb r8,[r7,#0]          ; gate = 1
080081B2  movs r4,#0               ; rec = 0
080081B4  loop:
080081B6   ldrb r1,[r6,#0]         ; r1 = G0[0]
080081B8   movs r0,#3              ; group = 3
080081BA   bl 0x080098EC           ; send (3, G0[0], rec)
080081BE..080081C6  rec++, so sánh rec < 0x23 (35)
080081CC  strb r9,[r7,#0]          ; gate = 0
080081D0  ...
```

**verified (static)**.

### 2.2 A1 — `0800A1A0` (USB A1, group 3 = ghi Bank 03)

Vào nhánh group 3 tại `0800A20A`:

```
0800A20A  cmp r6,#0x5              ; block <= 5 (0..5 hợp lệ, khác A2 chỉ 0..4?)
0800A20C  bhi 0x0800a252
0800A20E  cmp r7,#0x23             ; record <= 0x23 (0..35)
0800A210  bhi 0x0800a252
0800A212  add.w r12,r6,r6,lsl #3   ; block*9
0800A216  str.w r12,[sp,#0x40]
...
0800A2A0  r1 = 0x20000806 + (block*9)<<5 + rec*8   ; đích ghi
0800A2BA  cmp r7,#0x23             ; ghi record r35 -> không push
0800A2BC  beq 0x0800a244
0800A2BE  mov.w r8,#1
0800A2C2  lsl.w r8,r8,r6           ; bitmask = 1<<block
0800A2C6  cmp r4,#0x8              ; N (length) <= 8 ?
0800A2C8  bls 0x0800a324           ; nhánh 1 record
0800A2CA  ldr r7,[0x0800a5cc]      ; 0x200001C1 (gate)
0800A2CC  strb.w r9,[r7]           ; gate = 1
0800A2D0  ldrb.w r0,[r11]          ; G0[0]
0800A2D4  cmp r0,r6                ; mode == block ?
0800A2D6  b 0x0800a2e8
0800A2E8  bne 0x0800a306           ; không thì bỏ qua push
0800A2EA  movs r4,#0               ; rec = 0
0800A2EC  uxtb r2,r4
0800A2EE  ldrb.w r1,[r11]          ; r1 = G0[0]
0800A2F2  movs r0,#3               ; group = 3
0800A2F4  bl 0x080098EC            ; send (3, G0[0], rec)
0800A2F8  movs r0,#2
0800A2FA  bl 0x0800614E            ; delay(2)
0800A2FE..0800A304  rec++, < 0x23
0800A306  strb r5,[r7]             ; gate = 0
```

Nhánh `N ≤ 8` (1 record) tại `0800A324` **không so** `block == G0[0]`; nó gọi thẳng
`080098EC(3, G0[0], rec)` (`0800A324–0800A32C`) — tức **luôn truyền `G0[0]` làm block**
cho DSP, không truyền `block` của frame.

**verified (static)**.

---

## 3. Danh sách toàn bộ so sánh `G0[0]` (`b3cond_scan.py`)

| Nơi | Instruction | Ý nghĩa |
|---|---|---|
| `080081A8` | `cmp r0,r4` (r4 = block Bank03) | điều kiện trong §2.1 |
| `0800A2D4` | `cmp r0,r6` (r6 = block Bank03) | điều kiện trong §2.2 |
| `08006408` | `cmp r0,#3` | mode switch → `0800A0C0` nếu mode≠3 (khác ngữ cảnh) |
| `0800C352` | `cmp r0,#2` | main loop: mode hiện tại == 2 ? |
| `08006E82` | (không so) đọc PA15 | chọn nhánh restore — không liên quan |
| `0800858A–080085E6` | copy | USB A2/09/02, A2/09/03 (14B+G0[0]) |
| `0800A57A` | copy | USB A1/09/02 (ghi 8B G0) |

Không có chỗ nào khác so `block` với `G0[0]`. **verified (static)**.

---

## 4. `080098EC` — vì sao nhánh này no-op

`080098EC(group, p2, p3, flag)` (app_build_5A_uart_frame):

```
080098EC: 080098F6 cmp r0, #1
          080098F8 itt ne
          080098FA cmpne r0, #2
          080098FC itt ne
          080098FE cmpne r0, #3
          08009902 beq 0x080099EC      ; group == 1 | 2 | 3  -> return (không làm gì)
```
`080099EC` (`return`) — không set cờ, không ghi USART2. **verified (static)**.
(Group 4 = Bank04, group 9 = G0/G1/G2, group khác = 8 byte 0 — xem `startup-clock-dsp.md` §7.1.)

Ở nhánh Bank 03 còn gọi `0800982C` (sau khi set reply header, dùng cho reply USB) —
không liên quan USART2.

---

## 5. Đánh giá: dấu vết firmware dùng chung vs chức năng bị vô hiệu hóa vs đang hoạt động

| Giả thuyết | Bằng chứng | Kết luận |
|---|---|---|
| **A. Dấu vết firmware dùng chung (dead code do serializer bỏ group 3)** | `080098EC` return ngay với group 1/2/3; mọi caller group 3 (A1/A2) đều no-op; Bank03 không được gửi DSP ở chỗ nào khác; Bank03 runtime all zero; factory reset không khởi tạo Bank03 | **Ủng hộ mạnh / verified (static)** |
| **B. Chức năng bị vô hiệu hóa có chủ đích (feature disabled)** | Nhánh `block == G0[0]` vẫn còn nguyên logic, kiểm tra cả `N ≥ 9` vs `N ≤ 8`, `rec 0..0x22`, gate `0x200001C1`; điều kiện đã bị vô hiệu ở **đúng tầng** `080098EC` (một dòng `cmp r0,#3`). Cùng lúc A2 group 3 vẫn cho đọc/ghi Bank03 qua USB (không bị vô hiệu). ⇒ "vô hiệu hóa" xảy ra ở khâu gửi DSP, không phải khâu lưu trữ/handler | **Khả dĩ / tương đương A** (về mặt hành vi: dead) |
| **C. Còn hoạt động / có ý nghĩa chức năng** | Không có đường nào tới DSP; `080098EC(3,…)` không có side effect; không có cờ nào được set; A2 reply vẫn được trả qua USB (`0800982C`), nên "đọc Bank03 qua USB" hoạt động nhưng điều kiện `block == G0[0]` không tạo hiệu ứng nào | **Bác** |

Diễn giải họ sản phẩm: DCP680 (CHS) dùng **A1 group 3** để ghi/đọc bank `0x120`×6
(288 byte, xem `dsp-schema-compare.md`); ZAC-009 có Bank03 5 block cùng kích thước
288B. ⇒ rất có khả năng đây là **handler dùng chung của họ firmware**, và firmware
ZAC đã bỏ nhánh gửi DSP group 3 khi hợp nhất (hoặc DSP ZAC không dùng bank đó).
**unverified (data-based/peer)** cho phần này (suy từ họ sản phẩm, không thấy trong code ZAC).

---

## 6. Chi tiết phụ liên quan

* Giới hạn block khác nhau giữa A1/A2: A2 `08008082` không thấy `cmp block,#4` rõ ràng
  ngay trước (kiểm tra qua template 2 ảnh `0800D23E`/`0800D11E` và EEPROM); A1
  `0800A20A` cho `block ≤ 5` (0..5). Cần lưu ý khi mô tả GUI: Bank03 5 block vật lý
  (0..4) theo `bank03-analysis.md`, nhưng A1 cho phép tới 5 ⇒ block 5 sẽ ghi ra ngoài
  (chưa xác nhận hậu quả; chỉ ghi nhận, **không thử**).
* Ghi Bank03 có EEPROM hoá: `0800A232` ghi `0x400 + slot*0x1120 + block*0x120`; A2 đọc
  cùng công thức (`080080A4–080080BA`).
* `0800A2BE–0800A2C2` tính `bitmask=1<<block` → OR vào `0x20000238` (dirty output
  mask) tại `0800A31A`/`0800A342`; nghĩa là dirty mask được set **kể cả** khi push
  no-op. **verified (static)**.

---

## 7. Kết luận cuối

1. Điều kiện `block == G0[0]` là **có thật** (2 chỗ), nằm trong group 03, và **là dead
   code ở tầng USART2** vì `080098EC` return ngay với group 3.
2. Không có bằng chứng nó ảnh hưởng bất kỳ tham số nào đang hoạt động (Bank04, G0/G1/G2,
   PAD, preset). Chỉ ảnh hưởng duy nhất là **oto-OR dirty mask** `0x20000238`.
3. Mức tin cậy cao nhất cho phát biểu: **"dấu vết handler dùng chung của họ CHS, nhánh
   gửi DSP group 3 chưa hoặc không còn hoạt động (no-op)" — verified (static)**.
   Còn "tính năng bị vô hiệu hóa có chủ đích vì DSP ZAC không dùng Bank03" là
   **unverified (data-based/peer)**.

Script: `b3cond_scan.py` (output `b3cond_scan.out`), `u1_handler_dump.py`.
