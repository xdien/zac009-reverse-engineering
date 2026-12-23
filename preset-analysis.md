# ZAC-009 (MLPH-EV1.03) — Phân tích preset Bank 04 với offset đúng

Nguồn dữ liệu (chỉ đọc, không gửi lệnh USB):

| File | Thời điểm (UTC) | SHA-256 | Mode lúc export |
|---|---|---|---|
| `python-zac009/export-01/bank-04.bin` | 2026-12-22T12:17:44Z | `f11f8713d85faef971c1391476781f3b3a81c2d93cea28926f92a12c0b61ad72` | 0x02 |
| `/tmp/preset-mode4/bank-04.bin` | 2026-12-22T23:35:40Z | `7f615bd046db2df4b8924eb261c8304f2520ea84a137afb828f38d9df1571a0e` | 0x04 |
| `input/flash_64k.bin` | — | `97a5085c2266c5662e2079731440930fd150f8213fad218578b5ded06b4b2386` | firmware |

Mỗi Bank 04 = 10 block × 296 byte. Mỗi block = **37 record × 8 byte** (r00…r36), không phải
"31 entry × 12 byte". Các offset trong đề bài đã đúng và khớp với cấu trúc record 8 byte:

| Record | Offset | Nội dung quan sát được |
|---|---|---|
| r00–r30 | 0x000–0x0F7 | 31 record dạng EQ/crossover/delay (dữ liệu số, chưa gán nghĩa) |
| r31 | 0x0F8 | `01 00 58 02 00 00 00 06` (mode 04) / biến thể (mode 02) |
| r32 | 0x100 | 4 × u16 LE: `[60, 256, 16000, 256]` phổ biến ở mode 04 |
| r33 | 0x108 | **8 lane routing**, chỉ nhận giá trị `0x00` hoặc `0x64` |
| r34 | 0x110 | **KHÔNG phải padding**: `[id, 00, 38 00, F4 01, 01, 00]`, id = 1,2,3,4,1,2,3,4,6,5 |
| r35 | 0x118 | record đặc biệt `A4 01 38 00 F4 01 00 00/01` (hoặc biến thể `00 00 01 00 00 00 00 01`) |
| r36 | 0x120 | toàn 0x00 ở cả 2 export; **không nằm trong bulk 10×36 record** (bulk chỉ gửi r00…r35) |

Ghi đè lên một giả định trong đề bài: `0x110–0x117` không phải padding mà là record r34 có
giá trị thay đổi theo block (xem §4), nên không được bỏ qua.

---

## 1. r33 — routing matrix (8 lane) cho mode 0x02 và 0x04

Quy ước: H1..H10 = block index 0..9 theo thứ tự export. Mỗi byte là 1 lane 0..7; `64` = 0x64
(100), `00` = không route. Trong cả 2 export, r33 chỉ có 2 giá trị `0x00` và `0x64`.

### Mode 0x02

| Ch | r33 (lane 0→7) | lane khác 0 |
|---|---|---|
| H1 | `00 00 00 00 64 64 64 64` | 4,5,6,7 |
| H2 | `00 00 00 00 64 64 64 64` | 4,5,6,7 |
| H3 | `00 00 00 00 64 64 64 64` | 4,5,6,7 |
| H4 | `00 00 00 00 64 64 64 64` | 4,5,6,7 |
| H5 | `00 00 00 00 00 00 00 00` | — |
| H6 | `00 00 64 64 00 00 00 00` | 2,3 |
| H7 | `00 00 00 00 00 00 00 00` | — |
| H8 | `00 00 00 00 00 00 00 00` | — |
| H9 | `00 00 00 00 00 00 00 00` | — |
| H10 | `64 64 64 64 64 64 64 64` | 0..7 |

### Mode 0x04

| Ch | r33 (lane 0→7) | lane khác 0 |
|---|---|---|
| H1 | `64 00 00 00 00 00 00 00` | 0 |
| H2 | `00 64 00 00 00 00 00 00` | 1 |
| H3 | `00 00 64 00 00 00 00 00` | 2 |
| H4 | `00 00 00 64 00 00 00 00` | 3 |
| H5 | `64 64 64 64 64 64 64 64` | 0..7 |
| H6 | `64 64 64 64 64 64 64 64` | 0..7 |
| H7 | `64 64 64 64 64 64 64 64` | 0..7 |
| H8 | `64 64 64 64 64 64 64 64` | 0..7 |
| H9 | `64 64 64 64 64 64 64 64` | 0..7 |
| H10 | `00 00 00 00 00 64 00 00` | 5 |

Nhận xét cấu trúc:
- Mode 04: H1→lane0, H2→lane1, H3→lane2, H4→lane3 (đường chéo), H5..H9 = all-lane,
  H10→lane5.
- Mode 02: H1..H4 = lane 4..7, H6 = lane 2,3, H10 = all-lane, H5/H7/H8/H9 = 0.

---

## 2. r35 — record đặc biệt cho 2 mode

Tách record theo dạng `[u16 id][u16 a][u16 b][u8 c][u8 d]` (chỉ là cách đọc lại, chưa phải
ngữ nghĩa DSP):

| Mode | Ch | r35 | id | a | b | c | d |
|---|---|---|---|---|---|---|---|
| 0x02 | H1–H8 | `a4 01 38 00 f4 01 00 00` | 0x01A4 | 0x38 | 0x01F4 | 0 | 0 |
| 0x02 | H9 | `00 00 01 00 00 00 00 01` | 0x0000 | 0x0001 | 0x0000 | 0 | 1 |
| 0x02 | H10 | `00 00 01 00 00 00 00 01` | 0x0000 | 0x0001 | 0x0000 | 0 | 1 |
| 0x04 | H1–H8 | `a4 01 38 00 f4 01 00 01` | 0x01A4 | 0x38 | 0x01F4 | 0 | 1 |
| 0x04 | H9 | `a4 01 38 00 f4 01 00 00` | 0x01A4 | 0x38 | 0x01F4 | 0 | 0 |
| 0x04 | H10 | `a4 01 38 00 f4 01 00 01` | 0x01A4 | 0x38 | 0x01F4 | 0 | 1 |

Chỉ có 2 dạng:
- **Dạng A** (đầy đủ): `A4 01 38 00 F4 01 00 xx` — 8/10 block mode 02, 10/10 block mode 04.
- **Dạng B** (biến thể): `00 00 01 00 00 00 00 01` — chỉ H9,H10 ở mode 02.

Trong mọi block, `r34[2:6] == r35[2:6]` (cùng `38 00 F4 01`), nên r34 và r35 cùng một "họ"
record tham số; r34+6 = 1, r35+6 = 0; khác biệt chính là id (r34 = 1..6, r35 = 0x01A4) và byte 7.

---

## 3. So sánh 2 mode — các byte khác nhau

Tổng số byte khác giữa 2 export theo block (toàn 296 byte):

| Ch | Tổng khác | r31 | r32 | r33 | r34 | r35 | r00–r30 |
|---|---|---|---|---|---|---|---|
| H1 | 71 | 2 | 1 | 5 | 0 | 1 | 62 |
| H2 | 70 | 1 | 1 | 5 | 0 | 1 | 62 |
| H3 | 68 | 0 | 1 | 5 | 0 | 1 | 61 |
| H4 | 71 | 1 | 1 | 5 | 0 | 1 | 63 |
| H5 | 69 | 0 | 3 | 8 | 0 | 1 | 57 |
| H6 | 74 | 1 | 2 | 6 | 0 | 1 | 64 |
| H7 | 67 | 0 | 0 | 8 | 0 | 1 | 58 |
| H8 | 67 | 0 | 0 | 8 | 0 | 1 | 58 |
| H9 | 84 | 0 | 4 | 8 | 0 | 6 | 66 |
| H10 | 83 | 1 | 3 | 7 | 0 | 5 | 67 |

- **r34 giống hệt nhau giữa 2 mode** (0 byte khác) → r34 là metadata cố định theo kênh,
  không phụ thuộc mode.
- **r00–r30 khác 57–67/248 byte** mỗi block → EQ/crossover/delay bị thay đổi theo mode, tức là
  toàn bộ preset (không chỉ routing) khác nhau giữa 2 export.
- r31 khác: mode 02 có `r31[0]`=1 ở H3,H5,H7,H8,H9 và `r31[6]`=1 ở H1; mode 04
  **mọi block** `r31 = 01 00 58 02 00 00 00 06` (r31[0]=1, r31[6]=0). `r31[2:4]=58 02`
  (600) không đổi ở cả 2 mode.

---

## 4. r34 — cái mà đề bài tưởng là padding

`r34` (0x110–0x117) ở cả 2 export, cả 10 block:

| Ch | H1 | H2 | H3 | H4 | H5 | H6 | H7 | H8 | H9 | H10 |
|---|---|---|---|---|---|---|---|---|---|---|
| r34[0] | 1 | 2 | 3 | 4 | 1 | 2 | 3 | 4 | **6** | **5** |
| phần còn lại | `00 38 00 f4 01 01 00` cho mọi block |

`r34[0]` là 1..6 và lặp lại (1,2,3,4 rồi 1,2,3,4) — giống một **id nhóm/kênh** (1..6), không
đổi theo mode, không phải padding. Giả thuyết hợp lý: id hồ sơ loa/kênh (1..4 lặp cho 2 nhóm,
5/6 cho H10/H9) — **unverified**, chưa có consumer trong firmware MCU.

---

## 5. Pattern analysis: byte nào tương ứng output on/off?

### 5.1 Giả thuyết "lane = nguồn/phối, block = output, 0x64 = route-on"

Kiểm với mode 04 bằng dữ kiện người dùng nghe được (H1,H2,H5,H6,H7 full; H8 sub; H9 ?;
H3,H4,H10 im):

- Block nào có lane khác 0: H1(lane0), H2(1), H3(2), H4(3), H5..H9(all), H10(5).
- Nguồn test đang phát = lane 0 và 1 (giả định cặp stereo L/R). Khi đó các block "có tín hiệu"
  = H1, H2, H5, H6, H7, H8, H9 (7 block) — **khớp đúng** 7 output người dùng ghi nhận
  (H1,H2,H5,H6,H7 full + H8 sub + H9 ?). H3(lane2), H4(lane3), H10(lane5) không có lane 0/1
  → im — khớp.
- Đây cũng là **tập lane duy nhất** tạo ra đúng tập đó: H1 chỉ có lane0 → phải active;
  H2 chỉ lane1 → phải active; H3 chỉ lane2 → lane2 không active; H4 → lane3 không; H10 lane5
  → lane5 không active. Vậy active lanes ⊆ {0,1} và phải đủ cả 0,1.

**Kết luận (unverified, nhưng nhất quán):** trong mode 04, r33 là ma trận
[block = output] × [lane = nguồn], `0x64` = có route, `0x00` = không route; nguồn test tại
lane 0,1.

### 5.2 Mode 02 không thể giải thích chỉ bằng r33

Với cùng active lanes {0,1}, mode 02 dự đoán **chỉ H10** phát (H10 có lane 0,1; H1..H4 chỉ
lane 4..7; H6 lane 2,3; còn lại 0). Trong khi người dùng nghe **chỉ H3**. Và không thể chọn
tập lane nào khác để ra đúng H3, vì H1,H2,H3,H4 có cùng lane set {4,5,6,7} — hoặc cùng phát,
hoặc cùng im; H10 lại có tất cả lane. **→ r33 một mình không giải thích được mode 02.**

Các trường khác trong block cho thấy thêm 2 cờ ứng viên (mỗi cái chỉ đúng 1 phần):

| Cờ | Mode 02 | Mode 04 |
|---|---|---|
| `r31[0]`=1 | H3,H5,H7,H8,H9 | cả 10 block |
| `r31[6]`=1 | chỉ H1 | không block nào |
| `r35` dạng B | H9,H10 | không block nào |
| `r35[7]`=1 | H9,H10 | mọi block trừ H9 |
| `r32` | H6=1000; H7,H8=60; còn lại 20 | H9=[20,768,20000,768]; còn lại [60,256,16000,256] |

### 5.3 Mô hình ứng viên khớp cả 2 mode (fit 2 điểm — chưa xác minh)

```
audible(ch) = (r31[0] == 1)
           AND (r35[0] == 0xA4)                # dạng A, không phải dạng B
           AND (r33 có ít nhất 1 lane trong active_lanes)
active_lanes = {0, 1}
```

| Ch | Mode 02: r33∩ | r31[0] | r35 dạng A | → dự đoán | Người dùng | Mode 04: r33∩ | r31[0] | r35 A | → dự đoán | Người dùng |
|---|---|---|---|---|---|---|---|---|---|---|
| H1 | 0 | 0 | 1 | im | im ✓ | 1 | 1 | 1 | phát | full ✓ |
| H2 | 0 | 0 | 1 | im | im ✓ | 1 | 1 | 1 | phát | full ✓ |
| H3 | 1 | 1 | 1 | **phát** | full ✓ | 0 | 1 | 1 | im | im ✓ |
| H4 | 0 | 0 | 1 | im | im ✓ | 0 | 1 | 1 | im | im ✓ |
| H5 | 0 | 1 | 1 | im | im ✓ | 1 | 1 | 1 | phát | full ✓ |
| H6 | 0 | 0 | 1 | im | im ✓ | 1 | 1 | 1 | phát | full ✓ |
| H7 | 0 | 1 | 1 | im | im ✓ | 1 | 1 | 1 | phát | full ✓ |
| H8 | 0 | 1 | 1 | im | im ✓ | 1 | 1 | 1 | phát | sub ✓ (có tiếng) |
| H9 | 1 | 1 | **B** | im | im ✓ | 1 | 1 | 1 | **phát** | ? |
| H10 | 1 | **0** | **B** | im | im ✓ | 0 | 1 | 1 | im | im ✓ |

Mô hình này khớp **10/10** quan sát mode 02 và **9/10** mode 04, còn H9 mode 04 dự đoán
**có phát**. Cảnh báo: đây là fit trên 2 điểm dữ liệu; các cờ `r31[0]`, `r35` dạng A có thể
chỉ là tương quan, không phải nguyên nhân. Chỉ test thêm mode 00/01/03/05 mới kiểm chứng được.

### 5.4 H9 — kênh đặc biệt (quan trọng)

H9 khác biệt ở mọi mode:
- r00–r30: mode 04 **toàn bộ 31 record khác** so với 9 kênh còn lại (H1–H8, H10 giống nhau
  100%); mode 02 thì H9 **giống hệt H10** (31/31 record).
- r32 mode 04: `[20, 768, 20000, 768]` (của H9) vs `[60, 256, 16000, 256]` (9 kênh kia).
- r35: mode 02 dạng B (giống H10); mode 04 là dạng A nhưng `d=0` (9 kênh kia `d=1`).
- r34[0] = 6 (duy nhất; H10 = 5).
- r33 mode 04: all-lane (giống H5–H8) → theo routing matrix H9 **phải có tiếng**. Nếu thực tế
  H9 không phát, khả năng do: kênh không nối loa / dữ liệu EQ riêng (r00–r30) làm bị lọc /
  cờ khác ngoài r33. **Chưa xác minh** — cần đo riêng H9.

### 5.5 H8 "sub" khác "full" thế nào trong routing matrix?

**Trong r33: không khác gì.** Ở mode 04, H5,H6,H7,H8,H9 có r33 giống hệt nhau
(`64 64 64 64 64 64 64 64`), và **H7 vs H8 khác nhau đúng 1 byte trong toàn block: r34[0]**
(03 vs 04; byte 0x110). Toàn bộ r00–r30, r31, r32, r33, r35, r36 của H7 và H8 giống nhau
từng byte.

Vậy "sub" **không nằm trong routing matrix** và cũng không nằm trong dữ liệu EQ/crossover của
preset. Hai khả năng (đều chưa xác minh):
1. `r34[0] = 4` là id kiểu loa (loại 4 = sub) — khi đó H4 (cũng id 4) cũng là sub, nhưng H4
   im ở mode 04 nên không quan sát được; H1–H3 id 1–3 = full.
2. Loa vật lý nối vào output H8 là loa sub, preset giống H7.

---

## 6. Firmware: mode → routing?

Tất cả địa chỉ là VA trong `input/flash_64k.bin`; nguồn `verified-run/evidence/listing.tsv`.

### 6.1 "FUN_08006C3C" không phải mode switch handler

`0x08006C3C` là một instruction **bên trong `FUN_08006bc4`** (app_restore_settings):
```
08006c3c  movs r0,#0x4
08006c3e  strb r0,[r5,#0]      ; [0x200019d8] = G0[0] = 4
```
Đây là chỗ firmware ghi **mode factory default = 4** khi EEPROM không có magic BA/BB/BC
(nhánh factory-default của `08006bc4`, cùng chỗ với `080073f8(2, n)` ghi template preset).
Nó **không** xử lý mode do người dùng ghi.

Mode switch handler thực sự là **`FUN_0800a0c0`** (được gọi từ `A1 09 02` tại `0800a616`,
từ startup `08008f2c`, từ USART1 `0800b260/b652/b6c6`, từ phím `080071c0`, từ override PB8
`0800c35c/c376`).

### 6.2 A1 09 02 → FUN_0800a0c0 làm gì

1. `0800a57a–0800a5a0`: lưu G0[0..1] cũ, copy 8 byte payload vào G0 `0x200019D8`.
2. `0800a59a–0800a5fe`: `FUN_08006b48(0x0390, G0, 8)` — ghi EEPROM 0x390.
3. `0800a602–0800a616`: nếu G0[0] hoặc G0[1] đổi → gọi `FUN_0800a0c0(mode)`.
4. `0800a0c0`: gate G1+6 tạm 0 → gửi USART2 `09/r1`; TBB mode 0..5:
   - **chỉ mode 2 set PB9** (`0800a102`); mode 0,1,3,4,5 và ≥6 clear PB9;
   - sau đó gửi `09/r0` (chứa byte mode) xuống peer DSP qua USART2, khôi phục gate, gửi lại
     `09/r1`, đặt resend triple 9/0/1.
5. ACK `0x51` (len 0).

Không có bước nào trong đường này đụng tới block preset (`0x20000DA6`), r33, r35, hay bảng
template.

### 6.3 Không có bảng lookup mode → routing trong MCU

Các consumer của G0[0] (mode) trong toàn image (từ listing, refs tới `0x200019d8`):

| Địa chỉ | Việc dùng mode | Có đọc preset block? |
|---|---|---|
| `08006406` (ISR EXTI) | so `>2` → ghi cờ `0x20000024` | không |
| `08007090/080071a4..c6` | phím local: toggle 1↔3, gọi `0800a0c0` | không |
| `08007250` | bit hiển thị/led (preset meta) | không |
| `080081a6/080081b6/080085e0` | trả G0 cho USB A2 09 02 | không |
| `08008f2a` | startup đọc mode rồi gọi `0800a0c0` | không |
| `080098ec` (serializer USART2) | đóng gói `09/r0` gửi peer, mirror `200001d7` | không |
| `0800a0c0` | mode → PB9 | không |
| `0800a1a0` (A1 09 02) | ghi G0, so sánh, gọi `0800a0c0` | không |
| `0800aaa4` (USART1) | panel đặt/tăng/giảm mode, gọi `0800a0c0` | không |

**Kết luận (high, static):** MCU firmware không chứa bảng ánh xạ mode → r33/r35. Byte mode
chỉ đi ra ngoài bằng 2 đường: (a) PB9 GPIO (chỉ mode 2), (b) bản ghi `09/r0` gửi peer DSP
qua USART2. Việc mode ảnh hưởng routing thế nào, nếu có, nằm ở **firmware peer DSP** — không
có trong `flash_64k.bin` và chưa được dump. Mọi ánh xạ mode→routing hiện tại **unverified**,
phải suy từ export thực nghiệm của từng mode (script `test-all-modes.py`).

### 6.4 Preset lấy từ đâu (để giải thích vì sao bank-04 đổi giữa 2 export)

- 7 preset slot trong EEPROM, stride `0x1120`, base `0x400 + slot*0x1120`
  (`FUN_080073f8`, `08007370`). 10 block Bank 04 của mỗi slot ở `base + 0x5A0 + i*0x128`
  (`080073f8`: các địa chỉ `+0x5A0, +0x6C8, +0x7F0, +0x918, +0xA40, +0xB68, +0xC90,
  +0xDB8, +0xEE0, +0x1008`; Bank 03 là vùng khác).
- Block hiện hành trong RAM: base `0x20000DA6`, stride `0x128` (literal `08008450`).
- Template factory trong flash: bảng con trỏ `08008454..08008478` và `0800799c..080079c0`,
  cùng trỏ tới 10 block tại `0x0800C58E + i*0x128` (đã kiểm tra bằng đọc flash).
- Template r33 là **đường chéo**: H1→lane0, H2→lane1, H3→lane2, H4→lane3, H5→lane4,
  H6→lane5, H7→lane6, H8→lane7, H9→lane0, H10→lane1; template r35 `d=0`; r31 =
  `01 00 58 02 00 00 00 06` mọi block.
- Mode 04 export **không bằng template**: khác 79–109 byte/block; r33 chỉ trùng template ở
  H1–H4, H5–H9 bị đổi thành all-lane, H10 thành lane5. Mode 02 khác template 42–77 byte/block.

**Mode 0x04 (factory default) có preset đặc biệt không?** Không có bằng chứng. "Factory
default 4" chỉ là giá trị **byte mode** trong G0 khi EEPROM chưa khởi tạo; còn preset là
slot 0 độc lập. Template factory có r33 đường chéo, khác cả 2 export. Vì vậy mode 4 không
kéo theo preset riêng trong MCU.

**Vì sao Bank 04 khác nhau giữa 2 export?** Đường `A1 09 02` (mode switch) chỉ ghi G0 +
EEPROM 0x390 + PB9 + USART2, **không ghi block**. Các đường ghi được block (theo listing):
- `A1 04` qua USB (handler `0800802c`, `0800835c..080083b6` ghi `0x20000da6..0x2000180e` từ
  flash template; nhánh EEPROM đọc `slot*0x1120 + block*0x128 + 0x9A0`);
- chọn preset `08007370` ← UART1 `0800aaa4` (`0800b1f4/b42e/b48c`) hoặc main `0800c3dc`
  (nạp slot 0 từ EEPROM);
- UART1 chỉnh mức cập nhật r31+2 (`0800b342/b346`), không đổi r33/r35.

→ Nội dung Bank 04 bị thay bởi một đường khác (app hãng ghi preset hoặc chọn preset slot
khác) **tại thời điểm nào đó giữa 2 export**. **Unverified** đường nào; chắc chắn (static)
không phải do `A1 09 02`.

### 6.5 Trạng thái Bluetooth có query được qua USB không?

**Không** (static, high): `flash_64k.bin` không có stack/chuỗi Bluetooth; không có opcode
USB nào đọc trạng thái BT. Tín hiệu chọn nguồn duy nhất firmware tác động là **PB9** (set
khi mode = 2, clear ở 0,1,3,4,5,≥6) và **PB8** input ép mode 2; mode còn được gửi peer qua
USART2 `09/r0`. `G0+2` bit1 phản ánh peer status (`status & 0x30`), đó là trạng thái link
tới DSP, không phải trạng thái BT đã chứng minh.

Vì vậy script `test-all-modes.py` ghi lại `G0/G1/G2` mỗi mode làm bằng chứng phụ và đánh dấu
`usb_status_query_available: false`; muốn biết BT phải quan sát ngoài (LED, app điện thoại,
`bluetoothctl` trên host, hoặc đo chân PB9/PB8).

---

## 7. Đối chiếu với test thực tế của người dùng

| Ch | Người dùng mode 02 | Mô hình §5.3 mode 02 | Người dùng mode 04 | Mô hình §5.3 mode 04 |
|---|---|---|---|---|
| H1 | off | off | full | phát |
| H2 | off | off | full | phát |
| H3 | **full** | phát | off | off |
| H4 | off | off | off | off |
| H5 | off | off | full | phát |
| H6 | off | off | full | phát |
| H7 | off | off | full | phát |
| H8 | off | off | **sub** | phát |
| H9 | off | off | **?** | **phát** |
| H10 | off | off | off | off |

- Mode 02: khớp 10/10.
- Mode 04: khớp 9/10; H9 được dự đoán **có tiếng** (r33 all-lane, r31[0]=1) nhưng người dùng
  để "?" — cần kiểm tra H9 cụ thể.
- H8 "sub": routing giống hệt H7/H5/H6/H9; khác biệt duy nhất trong block là r34[0]=4.

---

## 8. Việc cần làm tiếp (chưa thực hiện — không gửi USB trong task này)

1. Chạy `test-all-modes.py --modes 00,01,03,05` để export Bank 04 các mode còn thiếu và
   kiểm chứng mô hình §5.3 (đặc biệt: mode nào bật lane nào, H9, r35 dạng B, r34[0]).
2. Test riêng output H9 ở mode 04 (và các mode khác) để phân biệt "không nối loa" / "bị lọc
   bởi EQ riêng" / "cờ khác ngoài r33".
3. Đo/nghe H4 nếu có thể (nếu r34[0]=4 là sub thì H4 cũng sub).
4. Nếu cần ánh xạ mode chính xác: trace USART2 khi đổi mode (chỉ quan sát) — xem peer DSP
   gửi/nhận gì; hoặc dump firmware peer (không có trong dữ liệu hiện tại).

---

## 9. Script tái lập phân tích (offline, không USB)

- `analyze_preset_correct.py` — dump r31/r32/r33/r34/r35/r36 + diff 2 mode
- `analyze_preset_vs_flash.py` — so sánh với template flash (10 block tại 0x0800C58E)
- `analyze_preset_records.py` — r00..r30, pairwise diffs, H7 vs H8
- `analyze_preset_h9.py` — H9 đặc biệt, r32/r34/r35 dạng u16
- `check_template_ptrs.py` — kiểm bảng con trỏ template trong flash
