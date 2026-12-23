# ZAC-009 (MLPH-EV1.03) — Command map USART1 (panel)

Phạm vi: **chỉ phân tích tĩnh/offline** từ `input/flash_64k.bin`
(`97a5085c…b2386`), `verified-run/evidence/listing.tsv`
(`1deaab52…6819`) và `verified-run/evidence/decompiled/0800aaa4.c`.
Không gửi lệnh, không ghi thiết bị, không thử bug.

Quy ước: **verified (static)** = thấy trực tiếp trong instruction/byte;
**unverified (data-based)** = suy từ dữ liệu; **unverified (peer)** = cần phía DSP.

---

## 1. Kết luận ngắn

1. Panel dùng **USART1** (`0x40013800`, PA9 TX / PA10 RX), **57600 8N1** (xem
   `startup-clock-dsp.md`), không phải USB (`0x40013800` xuất hiện ở
   `08009A70`, `08009A04`, `08009C04`, `08009DA0`…; USB HID dùng `77 77 77 EE`).
   **verified (static)**.
2. Handler chính là `0800AAA4` (`app_auxiliary_commands`, 3354 byte) được gọi mỗi vòng
   main loop tại `0800C220`. Nó chứa cả nhánh **A1** (TBB `0800B1CC`, sub `0x00..0x23`) và
   **A2** (TBB `0800AE0A`, sub `0x00..0x04, 0x0B..0x12, 0x23, 0x51`).
   **verified (static)**.
3. Request frame (7 byte, sau sync): `cmd(A1|A2) sub p1 p2 p3 XOR(byte0..4) A5`.
   Collector USART1 (`08009C04 → 08007D78`, source = 2) chỉ set cờ
   `0x2000016F` khi byte cuối == `0xA5`; handler kiểm XOR byte 0..4 == byte 5
   (`0800AAB2–0800AACA`). **verified (static)**.
4. Response frame (USART1 TX qua `08009A70`):
   * A1: `55 55 55 DD <len> 51 A1 <sub> … <xor> A5`
   * A2: `55 55 55 DD <len> 53 A2 <sub> <echo p1> … <xor> A5`
   * lỗi: `55 55 55 DD 04 52 56 A5`
   `len` = tổng số byte sau sync `DD`, **tính cả byte `len` và `A5`** (ví dụ A1 sub 1:
   `08 51 A1 01 f2 f3 xor A5` = 8 byte). **verified (static)**.
5. Không có sub nào chạm Bank 03. Sub duy nhất chạm Bank 04 là mức `r31+2`
   (`+0xFA`) của block 0..7 (A2 đọc; A1 ghi/±1) và **có bug biên** `block = sub − 0x0B`
   không kiểm `<10` (sub `0x15`→block 10 = `0x20001936`; sub `0x17..0x22`→block 12..23).
   Không có sub delay/phase. **verified (static)**; chỉ ghi nhận, không thử.
6. Không có sub USART1 nào dùng để **đọc** Bank 04 ngoài `r31+2`; không có sub đọc/ghi
   r00..r30 (EQ), r32, r33, r34, r35, r36. **verified (static)**.

---

## 2. Link layer

| Thành phần | Địa chỉ / giá trị | Tin cậy |
|---|---|---|
| USART1 base | `0x40013800` (TX `08009A70`, init `08009AB8→08009DA0`, IRQ `08009C04`) | verified |
| USART1 IRQ (vector 53 → `08009C04`) | đọc RXNE (`08009D2A`), DR (`08009E5C`), đẩy byte + source=2 vào `08007D78` | verified |
| Frame buffer request | `0x200007D2` (7 byte: `cmd sub p1 p2 p3 xor A5`) | verified |
| Cờ có frame | `0x2000016F == 1` (handler clear ở `0800AAB0`) | verified |
| Sync collector | `55 55 55 DD` (state machine `08007DC8–08007E14`: 3×55 → `state[7]=3`, `DD` → `state[6]=1`; thu 7 byte) | verified |
| TX byte | `08009A70` (ghi DR `08009E64`; chờ SR bit `0x40` = TC tại `08009D1C`) | verified |
| Baud | 57600 8N1 (xem `startup-clock-dsp.md` §3: BRR USART1 = `0x04E2`) | verified |
| Handler | `0800AAA4` gọi từ `0800C1EC→0800C220` | verified |

Request (từ panel hoặc giả lập):

```
55 55 55 DD  <cmd> <sub> <p1> <p2> <p3> <xor> A5
              cmd = A1 (ghi/điều khiển) | A2 (đọc)
              xor = cmd ^ sub ^ p1 ^ p2 ^ p3
```

Lưu ý: trong code handler tên biến: `f1 = frame[1] = sub`, `f2 = frame[2] = p1`,
`f3 = frame[3] = p2`, `f4 = frame[4] = p3`; các reply dưới đây echo `f2,f3`
(2 byte đầu của payload request).

---

## 3. Bảng subcommand A1 (TBB `0800B1CC`, `sub = frame[1]`, `sub ≥ 0x24` → im lặng)

Đầu vào chung: `r0=frame[3]`, `r1=G1.word0 (0x200019E0)`, `r2=G0[0] (0x200019D8)`,
`r3=slot hiện tại (0x2000022F)`, `r12=sub`. Reply chung: `08 51 A1 <sub> <f2> … <xor> A5`.

| Sub | Handler | Ý nghĩa / payload | Side effect | Reply (sau `55 55 55 DD`) | Tin cậy |
|---:|---|---|---|---|---|
| 0x00 | `0800B2C8→0800B8A2` | không hỗ trợ | không (im lặng) | — | verified |
| 0x01 | `0800B1F4` | chọn preset `08007370(frame[3])`; clamp `>6→0`; nếu slot occupied → `080073F8(1,slot)` (recall EEPROM) else `080073F8(3,slot)`; `080089E0` bulk gửi Bank04; copy tên 15B `0x20001936+slot*16` → slot 0 + ghi EEPROM `0x80` (15B); cập nhật `0x2000022F`, EEPROM `0x10` | chọn preset, nạp Bank04, bulk USART2 group4, ghi EEPROM | `08 51 A1 01 f2 f3 (f2^f3^F9) A5` | verified |
| 0x02 | `0800B24C` | đặt mode: `G0[0]=frame[3]` (**không clamp**) | `0x20000002=frame[3]`; EEPROM `0x390` 8B; `0800A0C0(mode)` (PB9, USART2 group9…); dirty flags | `08 51 A1 02 f2 f3 (f2^f3^FA) A5` | verified |
| 0x03 | `0800B2B8` | đặt `G1[0:2]=frame[3]` (u16, chỉ byte thấp khác 0) | `080098EC(9,0,1)` (gửi G1); EEPROM `0x398` 8B; dirty `E4=9,E5=0,E6=1` | `08 51 A1 03 f2 f3 (f2^f3^FB) A5` | verified |
| 0x04 | `0800B334` | đặt mức block4 & block5: `r31+2 = frame[3]*10` (u16, không clamp) | `080098EC(4,4,0x1F)` + `0800614E(2)` + `080098EC(4,5,0x1F)`; dirty flags | `08 51 A1 04 f2 f3 (f2^f3^F4) A5` | verified |
| 0x05 | `0800B428` | preset trước: `08007370(current-1)` (underflow `0-1=0xFF` → clamp 0) | như sub 1 | `08 51 A1 05 f2 f3 (f2^f3^FD) A5` | verified |
| 0x06 | `0800B486` | preset sau: `08007370(current+1)` (clamp >6→0 ⇒ wrap về 0) | như sub 1 | `08 51 A1 06 f2 f3 (f2^f3^FE) A5` | verified |
| 0x07 | `0800B4E4` | `G1[0:2] += 1` nếu `< 0x42 (66)` | `080098EC(9,0,1)`; EEPROM `0x398` 8B; dirty | `09 51 A1 07 f2 G1lo G1hi (f2^FE^G1lo^G1hi) A5` | verified |
| 0x08 | `0800B570` | `G1[0:2] -= 1` nếu `!=0` | như trên | `09 51 A1 08 f2 G1lo G1hi (f2^F1^G1lo^G1hi) A5` | verified |
| 0x09 | `0800B636` | mode giảm: nếu `G0[0] > 1` thì `-=1` | `0x20000002`; EEPROM `0x390` 8B; `0800A0C0`; dirty | `08 51 A1 09 f2 G0[0] <xor> A5` với `xor = f3 ^ f2 ^ F1` (dùng f3 của request, không phải G0[0]) | verified |
| 0x0A | `0800B6AA` | mode tăng: nếu `G0[0] < 3` thì `+=1` | như trên | `08 51 A1 0A f2 G0[0] <xor> A5` với `xor = f3 ^ f2 ^ F2` | verified |
| 0x0B..0x12 | `0800AC60` | đặt mức block = `sub−0x0B` (0..7): `r31+2 = frame[3]*10` (**không clamp**) | `080098EC(4,block,0x1F)`; dirty flags (`E4=4,E5=block,E6=0x1F`) | `08 51 A1 <sub> f2 f3 (f3^f2^sub^F0) A5` | verified |
| 0x13..0x22 | `0800AB58` | mức ±1 cho block = `sub−0x0B` (8..23): chẵn `0x13,15,…,21` = `+1` (clamp `<600`); lẻ `0x14,16,…,22` = `−1` (clamp `>0`) | ghi u16 `0x20000DA6 + block*0x128 + 0xFA`; `080098EC(4,block,0x1F)`; dirty flags | `08 51 A1 <sub> f2 f3 (f3^f2^sub^F0) A5` | verified |
| 0x23 | `0800B7FE` | `G0[3]=frame[3]`; lưu `G1[6]`, clear `G1[6]`, `080098EC(9,0,1)`, delay 10; EEPROM `0x390` **8B**; `080098EC(9,0,0)`; dirty flags; reply như sub 03; restore `G1[6]`; `080098EC(9,0,1)` | ghi `G0[3]`, pulse gate, ghi G0 EEPROM | `08 51 A1 03 f2 f3 (f2^f3^FB) A5` (sub reply = 03) | verified |
| ≥0x24 | `0800B2C8→0800B8A2` | không hỗ trợ | im lặng (không reply) | — | verified |

Ghi chú:

* `0x0B..0x12` và `0x13..0x22` **cùng công thức** `block = sub − 0x0B`; không có kiểm
  tra `block < 10`. Với `sub = 0x15` → `block = 10` → `0x20000DA6+0x1280+0xFA =
  0x20001A30`; `080098EC(4,10,0x1F)` đọc `0x20001A2E..0x20001A35` rồi gửi USART2.
  `sub = 0x17..0x22` → `block = 12..23` → `0x20001D86..0x2000283E`. **Chỉ ghi nhận tĩnh;
  không gửi/không thử.** **verified (static)**.
* Các reply dùng hằng xor cố định: 0x01→`F9`, 0x02→`FA`, 0x03→`FB`, 0x04→`F4`,
  0x05→`FD`, 0x06→`FE`, 0x07→`FE`, 0x08→`F1`, 0x09→`F1`, 0x0A→`F2`,
  0x0B..0x22→`F0` (kèm `sub` trong xor), 0x23→`FB` (như sub 3).
  Đây là hằng nằm trong instruction (`eor rX,rY,#imm`), không phải XOR chuẩn của frame.
  **verified (static)**.

### 3.1 Dirty flags / side-effect chung của A1 (và A2)

Sau mỗi lệnh có gửi USART2, handler ghi bộ "pending resend" (main loop
`0800C2AA–0800C304` sẽ gửi lại sau 3 vòng nếu `0x200001F6 > 3`):

| RAM | Ý nghĩa quan sát | Ghi bởi |
|---|---|---|
| `0x200001E4` | group (A1: 4/9 hoặc `sub`; A2: 4/9) | A1/A2 |
| `0x200001E5` | block / tham số 2 | A1/A2 |
| `0x200001E6` | record / flag (0x1F, 1, …) | A1/A2 |
| `0x200001F6` | counter (u16) đếm vòng main loop | main loop |
| `0x200001D8`/`0x200001D9` | cờ reply/session (set 1) | A1/A2 |
| `0x200001F4` | counter reset 0 | A1/A2 |
| `0x20000238` | dirty bitmask output: `|= (0x20 << block)` (A1 đặt mức) hoặc `0x20<<block` (A1 sub4: 0x600 = bit 4|5) | A1 |
| `0x20000200` | clear 0 | A1 |
| `0x200001C1` | "gate" tạm của serializer: set 0/1 quanh lời gọi `080098EC` | A1/A2 |

**verified (static)** cho vị trí/giá trị; ý nghĩa nghiệp vụ của các cờ là suy luận từ
main loop (`0800C2AA…`), **unverified**.

---

## 4. Bảng subcommand A2 (TBB `0800AE0A`)

Reply chung A2 thành công: `53 A2 <sub> <p1> … <xor> A5`; lỗi:
`55 55 55 DD 04 52 56 A5` (**không có** `53 A2`).

| Sub | Handler | Hành vi | Reply (sau `55 55 55 DD`) | Tin cậy |
|---:|---|---|---|---|
| 0x00 | `0800AE38` | không hỗ trợ | `04 52 56 A5` | verified |
| 0x01 | `0800AE6C` | đọc tên slot `p1=frame[2]` (không clamp): 15B tại `0x20001936 + p1*16`; đếm số byte printable `0x21..0x7E` = `cnt`; gửi `cnt` byte printable | `(cnt+7) 53 A2 01 p1 <name> <xor> A5`; `xor = p1 ^ (cnt+7) ^ F0 ^ XOR(name)` | verified |
| 0x02 | `0800AF1C` | đọc mode = `G0[0]` | `0A 53 A2 02 p1 G0[0] 01 03 <xor> A5`; `xor = p1 ^ F9 ^ G0[0] ^ 01 ^ 03` | verified |
| 0x03 | `0800AF84` | đọc `G1[0:2]` (word0) | `0D 53 A2 03 p1 G1[0] G1[1] 00 00 42 00 <xor> A5`; `xor = p1 ^ FF ^ G1[0] ^ G1[1] ^ 42` | verified |
| 0x04 | `0800B002` | đọc mức block 4: `u16[0x20000DA6+0x59A] / 10` (`0x59A = 4*0x128+0xFA`) | `0D 53 A2 04 p1 lo hi 00 00 3C 00 <xor> A5`; `xor = p1 ^ F8 ^ lo ^ hi ^ 3C` | verified |
| 0x05..0x0A | `0800AE38` | không hỗ trợ | `04 52 56 A5` | verified |
| 0x0B..0x12 | `0800AD54` (qua `0800B092/9A/A2/AA/B2/BA/C2/CA`) | đọc mức block = `sub−0x0B` (0..7): `u16[0x20000DA6 + block*0x128 + 0xFA] / 10` | `0D 53 A2 <sub> p1 lo 00 00 00 3C 00 <xor> A5`; `xor = p1 ^ sub ^ FC ^ lo ^ 3C` | verified |
| 0x0E | `0800B0AA` | = block 3 (cùng `0800AD54`) | như trên | verified |
| 0x0F | `0800B0B2` | = block 4 | như trên | verified |
| 0x10 | `0800B0BA` | = block 5 | như trên | verified |
| 0x11 | `0800B0C2` | = block 6 | như trên | verified |
| 0x12 | `0800B0CA` | = block 7 | như trên | verified |
| 0x23 | `0800B0D2` | đọc `G0[3]` | `0D 53 A2 23 p1 G0[3] 00 00 00 42 00 <xor> A5`; `xor = p1 ^ FF ^ G0[3] ^ 42` | verified |
| 0x51 | `0800B14A` | lệnh "ping/version" cố định | `05 51 53 07 A5` (không có xor) | verified |
| khác | `0800AE38` | `sub ∈ 0x13..0x22, 0x24..0x50, >0x51` | `04 52 56 A5` | verified |

Side effect phụ của các nhánh A2 đọc (giống A1): ghi `0x20000200=0`,
`0x200001D8=1`, `0x200001F4=0`, `0x20000238 |= (0x20<<block)`,
`0x200001D9=1`, `0x200001F6=0`, `0x200001E4=4`, `E5=block`, `E6=0x1F`.
**verified (static)** cho vị trí; ý nghĩa "session/notify" là suy luận.

Ghi chú A2:
* A2 `0x02` chỉ trả `G0[0]` (1 byte), không trả toàn bộ 8B G0.
* A2 `0x03` trả `G1` 2 byte đầu (word0) + hằng `00 00 42 00`.
* A2 không có sub 0x05/0x06 (khác với ghi chú cũ "8 mục + nhánh so sánh").
* Không sub A2 nào chạm Bank 03/04 ngoài block 4 `r31+2` ở sub 0x04 và 0x0B..0x12.

---

## 5. Call graph (USART1)

```
0800C1EC (app_main)
 ├─ 080097A4  (USB HID parse)
 ├─ 0800AAA4  (USART1 panel handler)           <-- mỗi vòng loop (0800C220)
 │    ├─ 08009A70  USART1 byte TX (0x40013800; chờ SR.TC 0x40)
 │    ├─ 080098EC  build/send 5A frame USART2 (group 1/2/3 = return ngay)
 │    │    └─ 08009A4C  USART2 byte TX (0x40004400)
 │    ├─ 08006B48  EEPROM paged write (I2C bit-bang PB6/PB7)
 │    ├─ 0800614E  delay busyloop
 │    ├─ 08007370  app_select_preset → 080073F8 (preset block IO), 080089E0 (bulk group4)
 │    ├─ 0800A0C0  mode_apply (PB9 = GPIOB BSRR/BRR 0x200; USART2 group9)
 │    └─ 080066A4 / 080066A8  GPIO BRR/BSRR (PB9)
 ├─ 08009C04  USART1 IRQ (vector 53 → thunk 08009C04; RXNE 0x525)
 │    └─ 08009E5C (read DR) → 08007D78 (collector, source=2) → frame buffer 0x200007D2
 └─ 08008F2C  mode_apply lúc startup (sau khi GPIO PA15 kiểm tra)
```
Nguồn: listing.tsv + `function_map.csv` (`0800AAA4 app_auxiliary_commands`,
`080098EC app_build_5A_uart_frame`, `08009A4C app_usart2_byte_tx`,
`08009AB8 app_init_usarts`, `08007370 app_select_preset`,
`080073F8 app_preset_block_io`, `08009C04 app_vector_53 = app_usart1_irq`).
**verified (static)**.

---

## 6. Response frame mẫu (tính từ code, không gửi)

Ví dụ request A1 sub 0x04 với p1=0x00, p2=0x0C, p3=0x00 (đặt mức block4/5 = 120):

```
55 55 55 DD  A1 04 00 0C 00  F1?  A5   ; xor = A1^04^00^0C^00 = A9
```
(giá trị xor request phải tự tính; handler từ chối nếu sai). Reply:
`55 55 55 DD 08 51 A1 04 00 0C F8 A5` (vì `f2^f3^F4 = 00^0C^F4 = F8`).
Với A2 sub 0x02 (p1=0, mode=4):
`55 55 55 DD 0A 53 A2 02 00 04 01 03 <xor> A5` (`xor = 00^F9^04^01^03 = FF`).
Đây là **suy ra tĩnh** từ các hằng trong listing; không phải capture thực. **verified (static)** cho công thức.

---

## 7. Sub không dùng / no-op / giới hạn

* A1 `sub = 0x00` và `sub ≥ 0x24`: im lặng hoàn toàn (không reply). **verified**.
* A2 `sub = 0x00, 0x05..0x0A, 0x13..0x22, 0x24..0x50, >0x51` → lỗi `52 56`.
  **verified**.
* A1/A2 chỉ chạm `r31+2` của Bank 04; **không** chạm Bank 03, EQ r00..r30, r32..r36.
  **verified**.
* Bug tĩnh: `block = sub−0x0B` không check `<10` (A1 `0x13..0x22` và `0x0B..0x12`).
  Chỉ ghi nhận; **không gửi frame bug**.

---

## 8. Điểm chưa xác minh

* Ý nghĩa vật lý của "mức" (`r31+2`, `G1.word0`): MCU chỉ scale ×10/÷10 (panel) và
  raw (USART2); đơn vị thật (dB/0.1 dB/…) **unverified (peer)**.
* Ai là "panel" thực tế (màn hình/TOSLINK?) và timing retry — **unverified**; cần
  capture USART1 khi có thiết bị (dùng `u2dec.py --chans 0:TX,1:RX` sau khi sửa
  `--baud 57600`; xem `usart2-decoder/README.md`).
* `G0[3]`, `G1[2]`, `G1[5]`, `G2` chỉ được đọc/ghi như byte thô qua sub 0x23/A2 0x23;
  ngữ nghĩa **unverified**.

Script dùng cho mục này: `u1_handler_dump.py`, `u1_dump2.py` (TBB decode), `u1_a1_handler.txt`,
`u1_a2_handler.txt` (dump instruction kèm literal resolved).
