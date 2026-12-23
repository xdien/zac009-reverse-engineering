# ZAC-009 (MLPH-EV1.03) — Giải mã global G0 / G1 / G2

Chỉ phân tích tĩnh/offline. Nguồn: `input/flash_64k.bin` (`97a5085c…b2386`),
`verified-run/evidence/listing.tsv` (`1deaab52…6819`), decompiled
`08006bc4.c`, `0800aaa4.c`, `0800802c.c`, `0800a1a0.c`, `0800a0c0.c`,
`08009c30`/`080098ec` (listing), `i2c-sr-extract/transactions.json`.

Quy ước: **verified (static)** / **unverified (data-based)** / **unverified (peer)**.

---

## 1. Kết luận ngắn

1. **G0/G1/G2 là 3 khối 8 byte liền nhau** trong RAM:
   * G0 `0x200019D8..0x200019DF`
   * G1 `0x200019E0..0x200019E7`
   * G2 `0x200019E8..0x200019EF`
   Tổng 24 byte; **EEPROM `0x390..0x3A7`** (G0 `0x390`, G1 `0x398`, G2 `0x3A0`).
   **verified (static)** qua literal `0x08006F74 → 0x200019D8` (restore) và các
   `FUN_08006B48(0x390/0x398/0x3A0, …)`.
2. **Đính chính "G2 50 byte"**: 50 byte là một blob khác ở **`0x200019A6`**
   (EEPROM `0x355`), được A2/09/40 trả về (USB). Nó **không phải G2**;
   G2 thật (A2/09/06) là 8 byte tại `0x200019E8` = `06 0C 0F 12 16 17 00 00`.
   **verified (static)** (A2/09/06: `080085B4–080085CA`, copy 8 byte từ `[0x200019D8+0x10]`).
3. Trường được firmware **xử lý logic** (không chỉ copy) chỉ gồm:
   * `G0[0]` = **mode** (0..5, factory 4; được switch qua A1 sub 02/09/0A, main loop
     `0800C1EC–0800C37C`, nút local `080071A4–080071C0`, USART1).
   * `G0[2]` = cờ: bit0 (`0x01`) set sau boot; bit1 (`0x02`) set/clear theo status DSP
     (`08009C82–08009C9A`: `if (status & 0x30) G0[2] |= 2 else &= ~2`).
   * `G1[0:2]` = u16 (word0): default `0x003C` (60), max `0x0042` (66) qua panel
     (A1 sub 07/08), A1 sub 03 ghi trực tiếp byte; serializer gửi raw, trừ khi
     `G1[6]==0` thì byte 0 bị ép 0 (`080099A0–080099AE`).
   * `G1[6]` = cờ **gate**: default 1 (restore `08006F5C`); bị clear tạm trong
     `0800A0C0`/`080089E0`/A1 sub 0x23 rồi restore.
   * `G2`: chỉ được restore/factory init và A1/09/06 ghi; gửi USART2 group 9 record 2.
     Không có consumer nội bộ. **verified (static)** cho việc "không consumer".
4. Các byte còn lại (`G0[1]`, `G0[3]`, `G0[4..7]`, `G1[2]`, `G1[3..5]`, `G1[7]`,
   `G2[0..7]`) chỉ được đọc/ghi/copy thô ⇒ ngữ nghĩa **unverified**.
5. **Capture I²C boot (`i2c-sr-extract`)** chỉ thấy 1 read tại `0x390` dài **15 byte**:
   `02 00 03 00 00 00 00 04 40 03 40 00 0C 00 80` (sample 1.766.941, 1 MHz) rồi
   read `0x3B0` 1 byte = `0xFF`. Nội dung 15 byte này **không khớp** layout 24 byte
   G0/G1/G2 của firmware hiện tại (G1 word0 sẽ là `0x0340`, `G1[2]=0x40`, …).
   ⇒ capture **không dùng được để xác nhận G0/G1/G2**; chi tiết §7.

---

## 2. Bảng tổng hợp

| Khối | RAM | Size | EEPROM | Template/factory | Ghi bởi | Đọc bởi | Gửi DSP |
|---|---|---:|---|---|---|---|---|
| G0 | `0x200019D8` | 8 | `0x390..0x397` | factory: `04 00 ?? 00 00 00 00 00` (chỉ ghi [0]=4,[1]=0,[3]=0; [2] do restore đặt =1 sau) | `08006BC4` (restore/factory), A1/09/02 `0800A57A`, A1 sub 02/09/0A (`0800AAA4`), USART2 IRQ (`G0[2]` bit1), main loop (`mode 2`) | A1/A2 panel, USB A2/09/02, `0800C34C/368`, `080098EC(9,0,0)` | group 9 rec 0 |
| G1 | `0x200019E0` | 8 | `0x398..0x39F` | factory: `3C 00 19 00 00 32 01 ??` (G1[7] không ghi) | restore, A1/09/05 `0800A636`, A1 sub 3/7/8, `0800A0C0` (gate), `080089E0` (gate) | A1/A2 panel (word0), USB A2/09/05, `080098EC(9,0,1)` | group 9 rec 1 |
| G2 | `0x200019E8` | 8 | `0x3A0..0x3A7` | `06 0C 0F 12 16 17 00 00` | restore, A1/09/06 `0800A674` | USB A2/09/06, `080098EC(9,0,2)` | group 9 rec 2 |
| 50B blob | `0x200019A6` | 0x32 | `0x355..0x386` | `0x0800C55C` = 50×0x00 | restore/factory (copy), A1 handler `0800A968` (xem §6) | USB A2/09/40 | không |

Lưu ý: khối `0x20001936` (7 slot × 16 byte = 0x70) là **tên preset**, không phải G0/G1/G2:
`0800855C/08008570` (A2/09/00/01, 15 byte), `080073AC–080073C6` (copy tên khi chọn preset),
EEPROM `0x80 + slot*0x10` (15 byte, restore `08006E1E–08006E3C`).

---

## 3. G0 — field layout

```
offset  value(obs mode02)  value(obs mode04)  factory   ý nghĩa đã xác minh
[0]     02                 04                 04        mode (0..5; ui ±1 clamp 1..3)
[1]     00                 00                 00        không rõ (chỉ copy)
[2]     03                 03                 01→03     flags: bit0 = 1 (boot/ready)
                                                         bit1 = peer status (DSP status&0x30)
[3]     00                 00                 00        G0[3] (A1 sub 0x23 ghi; A2 0x23 đọc)
[4..7]  00 00 00 00        00 00 00 00        00...     không rõ / chỉ copy (A1/09/02)
```

### 3.1 Mode (`G0[0]`)

| Nguồn | Hành vi | Tin cậy |
|---|---|---|
| Factory (`08006C3C–08006C40`) | `G0[0]=4`, `G0[1]=0`, `G0[3]=0`; ghi 24B `0x390` | verified |
| Restore (`08006E76–08006E7E`) | đọc 24B EEPROM `0x390` vào `0x200019D8` (sau khi kiểm marker `BA/BB/BC` `0x08006C20–08006C3A`; nếu không có → factory) | verified |
| Sau restore (`08006E82–08006E90`, `08006F6C`) | đọc PA15 (`GPIOA bit 0x8000`); **G0[2] bit0 = 1** (cả hai nhánh đều dùng `r6=1`) | verified |
| Main loop (`0800C324–0800C37C`) | đọc **PB8** (`08006696(GPIOB=0x40010C00, 0x100)`, literal `0800C450`); nếu `==1` và `G0[0]!=2` → lưu mode cũ `0x20000003`, đặt `G0[0]=2`, `0800A0C0`; nếu `==0` và đang ở mode 2 → khôi phục mode cũ (`0800C368–0800C37A`) | verified cho instruction; ý nghĩa "nguồn/chức năng PB8" unverified |
| Nút local (`080071A4–080071C0`) | nếu `G0[0]==1` → `G0[0]=3` else `G0[0]=2`; ghi EEPROM `0x390` 8B; `0800A0C0` | verified |
| USART1 A1 sub 02 | `G0[0] = frame[3]` (không clamp) | verified |
| USART1 A1 sub 09 / 0A | `−1` nếu `>1` / `+1` nếu `<3` | verified |
| USB A1/09/02 (`0800A57A–0800A622`) | 8B payload → `0x200019D8`; EEPROM `0x390` 8B; nếu mode đổi → `0800A0C0` | verified |
| `0800A0C0(mode)` TBB (`0800A0EC`, 6 case 0..5) | `mode==2`: **set PB9** (`BSRR 0x200`, `0800A102→080066A8`); các mode khác: **clear PB9** (`BRR 0x200`, `080066A4`). Trong lúc switch: clear `G1[6]`, gửi `080098EC(9,0,1)` / `(9,0,0)` có delay, restore `G1[6]`, set dirty `E4=9,E5=0,E6=1` | verified (static) |

### 3.2 `G0[2]` (flags)

| Bit | Nguồn | Hành vi |
|---:|---|---|
| 0 (`0x01`) | `08006E90` / `08006F6C` | set `1` sau khi restore đọc EEPROM (mọi nhánh) |
| 1 (`0x02`) | `08009C82–08009C9A` (USART2 IRQ) | `status = byte[15]` của frame DSP 17 byte; nếu `(status & 0x30) != 0` → `G0[2] |= 2`; nếu `==0` → `G0[2] &= ~2`. Quan sát `G0[2]=3` ⇒ peer đã gửi status có bit 4/5. |
| khác | — | không có instruction nào set; giữ 0 |

### 3.3 `G0[3]`

* Ghi: A1 sub `0x23` (`0800B7FE`: `strb frame[3], [G0+3]`) và USB A1/09/02 (copy 8B).
* Đọc: panel A2 sub 0x23 (`0800B10E`: `ldrb r4,[G0+3]` → reply).
* Trong A1 sub 0x23, sau khi ghi `G0[3]`, handler ghi EEPROM `0x390` **8 byte** (chỉ G0)
  và gửi `080098EC(9,0,1)`/`(9,0,0)` với gate `G1[6]` tạm clear.
* Ngữ nghĩa: **unverified**.

### 3.4 `G0[4..7]`

* Chỉ bị ghi bởi USB A1/09/02 (8B) hoặc restore (24B); đọc bởi A2/09/02 (8B) và
  `080098EC(9,0,0)` (DSP). Không có consumer nào khác. **unverified**.

---

## 4. G1 — field layout

```
off  bytes   default   observed   ghi bởi                    đọc bởi
0    2       3C 00     42 00      restore; A1/09/05;          A2 panel sub 03 (2 byte);
                                 A1 sub 03 (byte->word0);    USB A2/09/05;
                                 A1 sub 07 (+1, max 42);     CPU: serializer g9r1,
                                 A1 sub 08 (-1, min 0)       panel 0800B1BC
2    1       19        19         restore                     chỉ copy/serialize? xem dưới
3    1       00        00         restore                     chỉ copy
4    1       00        00         restore                     chỉ copy
5    1       32        32         restore                     chỉ copy
6    1       01        01         restore (set 1);            CPU: serializer g9r1,
                                 A1 sub 23 (pulse 0→1);      A2/09/??, 0800A0C0, 080089E0
                                 Ạ0A0C0/080089E0 (tạm 0)
7    1       00        00         restore                     chỉ copy
```

Ghi chú:

* **`G1[0:2]`**: panel chỉ đọc/ghi word; A2 sub 03 trả `G1[0], G1[1]` (kèm hằng
  `00 00 42 00`); A1 sub 07/08 ±1 clamp `0..0x42` (66). `0x200001E4/E5/E6` dirty
  sau mỗi lần ghi. Giá trị 66 quan sát khớp max; 60 là default factory.
  **Encoding/đơn vị vật lý: unverified (peer)** (có thể là master volume/level).
* **`G1[6]`**: "gate" — khi `0`, serializer group 9 record 1 ép byte 0 gửi xuống là `0`
  (`080099A6–080099AE`); `0800A0C0` (mode switch) clear → gửi g9r1/g9r0 → restore;
  `080089E0` (bulk Bank04) cũng clear → `080098EC(9,0,1)`/`(9,0,0)` → restore;
  A1 sub 0x23 clear → ghi EEPROM `0x390` 8B → gửi g9r0 → restore.
  **verified (static)** cho cơ chế; ý nghĩa ("mute toàn cục tạm thời" / "gate") **unverified**.
* `G1[2]` (default 0x19 = 25), `G1[5]` (default 0x32 = 50): không có instruction nào đọc
  riêng; giá trị này trùng kiểu "25/50" trong template; **unverified**.
* `G1[7]` luôn `00` trong mọi nguồn đã có.

---

## 5. G2 — field layout

```
off  bytes   default (factory & A2/09/06 quan sát)
0    1       06
1    1       0C
2    1       0F
3    1       12
4    1       16
5    1       17
6    1       00
7    1       00
```

* Ghi: restore 24B (EEPROM `0x3A0..0x3A7`), factory (`08006C62–08006C7E`), USB
  A1/09/06 (`0800A674–0800A6A4` → ghi `0x200019E8`, `080098EC(9,0,2)`, EEPROM `0x3A0` 8B).
* Đọc: USB A2/09/06 (`080085B4–080085CA`, 8 byte), serializer group 9 record 2
  (`0800999C–080099A0`: `r0 = 0x200019D8 + rec*8`).
* Không có consumer MCU nào khác (không so sánh/scale/clamp). **verified (static)**.
* Ngữ nghĩa 6 số 06,0C,0F,12,16,17: **unverified**. Có thể là bảng nhỏ (6 giá trị tăng dần)
  hoặc tham số cấu hình; không có chuỗi/bảng tra trong firmware giải thích.

---

## 6. Blob 50 byte tại `0x200019A6` / EEPROM `0x355` (không phải G2)

* Factory (`08006DCC–08006DD6`): copy 50 byte từ flash `0x0800C55C` (toàn 0) → EEPROM `0x355`.
* Restore (`08006E04–08006E14`): đọc 50 byte EEPROM `0x355` → `0x200019A6`.
* USB A2/09/40 (`08008774–08008788`): trả 50 byte từ `0x200019A6`.
* USB A1/09/40 (`0800A77C–0800A7B6`): nhận ≤50 byte payload → stack buffer → `080087FC(0, …)`
  (hàm `080087FC` ghi name/EEPROM? xem §6.1). Ghi `0x200019A6` tại `0800A968` (nhánh A1/09
  khác, khi payload dài).
* Trong thực tế quan sát A2/09/40 = 50 byte 0. **verified** cho vị trí/size; ý nghĩa
  (có thể "resend table"/bảng chờ peer) **unverified**.

### 6.1 Ghi chú `080087FC`
`080087FC` được gọi bởi A2/09/42 (đọc tên từ `0x20000782`), A1/09/40 (`0800A7A0`),
A1/09/14/15? (`0800A75A`). Nó nhận (index, buffer, len) và thao tác với EEPROM/name —
xem `080087FC` listing nếu cần. Không thuộc G0/G1/G2.

---

## 7. Đối chiếu capture I²C (`i2c-sr-extract`)

Nguồn: `i2c-sr-extract/transactions.json` (193 transaction; parse từ capture 1 MHz,
SDA/SCL bit0/bit1). Đã lọc các read có pointer quanh `0x300..0x3B0`:

| #tx | sample | pointer | len | data |
|---:|---:|---:|---:|---|
| 162/163 | 1.766.855 / 1.766.941 | `0x0390` | **15** | `02 00 03 00 00 00 00 04 40 03 40 00 0C 00 80` |
| 174/175 | 1.768.291 / 1.768.377 | `0x03B0` | 1 | `FF` |

Đối chiếu với code hiện tại:

* Read `0x390` của restore (`08006E76–08006E7E`) dài **0x18 = 24 byte**, không phải 15.
* 15 byte quan sát nếu đọc như G0(8)+G1(7):
  `G0 = 02 00 03 00 00 00 00 04`, `G1[0..6] = 40 03 40 00 0C 00 80`.
  Không khớp G0/G1 quan sát runtime (`02 00 03 00 00 00 00 00`,
  `42 00 19 00 00 32 01 00`) cũng không khớp factory (`04 00 01 00 00 00 00 00`,
  `3C 00 19 00 00 32 01 00`).
* Read `0x3B0` 1 byte = `0xFF` khớp restore (`08006ECE–08006ED6`: `08006A10(0x3B0, 0x200001B8, 1)`).
  Điều này cho thấy capture thu đúng đoạn restore, nhưng nội dung EEPROM/độ dài read
  **khác firmware hiện tại** (có thể firmware/revision khác, hoặc decode của tool bị
  cắt ở 15 byte; bản thân raw decode bằng script tự viết không đủ tin cậy vì timing
  SCL ~1–2 sample/bit).
* **Kết luận**: không dùng capture này làm bằng chứng cho layout G0/G1/G2; nó
  **mâu thuẫn** với layout tĩnh (24 byte) ⇒ ghi nhận là **unverified/data conflict**.
  Cần EEPROM dump (slot 0..6) hoặc capture đủ 24 byte để kết luận.

---

## 8. Nơi đọc/ghi tổng hợp (verified static)

| Địa chỉ | Việc | Nguồn |
|---|---|---|
| `08006C3E–08006C7E` | factory default G0/G1/G2 (24B) | `08006BC4` |
| `08006C84–08006C8A` | ghi EEPROM `0x390` 24B | `08006BC4` |
| `08006E76–08006E7E` | đọc EEPROM `0x390` 24B → `0x200019D8` | `08006BC4` |
| `08006F5C` | `G1[6]=1` sau restore | `08006BC4` |
| `08006E82–08006E90` / `08006F6C` | `G0[2]` bit0 =1 | `08006BC4` |
| `0800A0C8–0800A13C` | mode_apply: gate `G1[6]`, PB9, g9r1/g9r0 | `0800A0C0` |
| `0800A57A–0800A622` | USB A1/09/02 ghi G0 8B | `0800A1A0` |
| `0800A636–0800A672` | USB A1/09/05 ghi G1 8B | `0800A1A0` |
| `0800A674–0800A6A8` | USB A1/09/06 ghi G2 8B | `0800A1A0` |
| `0800858A–08008596` | USB A2/09/02 đọc G0 8B | `0800802C` |
| `080085A0–080085B2` | USB A2/09/05 đọc G1 8B | `0800802C` |
| `080085B8–080085CA` | USB A2/09/06 đọc G2 8B | `0800802C` |
| `080085D0–080085E6` | USB A2/09/03: 14B (`0x200007EA+8`) + `G0[0]` + len | `0800802C` |
| `0800999C–080099B8` | serializer g9: rec 0=G0,1=G1,2=G2; gate G1[6] | `080098EC` |
| `08009C82–08009C9A` | USART2 IRQ cập nhật `G0[2]` bit1 | `08009C30` |
| `0800B1BC` | panel A1 đọc `G1.word0`, `G0[0]` | `0800AAA4` |

Script: `glob_scan.py`, `glob_scan2.py`, `glob_i2c.py`, `glob_i2c3.py`,
`glob_i2c_dec*.py` (decode raw I²C; xem giới hạn §7).

---

## 9. Việc chưa xác minh / cần làm thêm

1. EEPROM thực (offset `0x390..0x3A7`) — cần dump để so với RAM; hiện **unverified**.
2. `G0[1]`, `G0[3]`, `G0[4..7]`, `G1[2]`, `G1[5]`, `G2` — cần firmware DSP hoặc capture
   USART2 group 9 (bytes tương ứng) kèm thay đổi tham số để suy nghĩa.
3. Capture I²C mâu thuẫn §7 — cần capture lại hoặc sigrok-cli decode lại từ `.sr`.
