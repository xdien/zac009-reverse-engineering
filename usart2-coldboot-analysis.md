# USART2 cold boot — decode offline capture 60 s (ZAC-009, 2026-12-31)

Phạm vi: **chỉ phân tích offline** capture đã có. Không inject UART, không ghi
firmware, không đổi cấu hình phần cứng, không mở cổng serial/HID. Mọi kết luận
đều là suy ra từ chính capture (và đối chiếu với phân tích tĩnh đã có trong
repo).

Nguyên tắc phân loại dùng trong tài liệu này:

* **CONFIRMED** — thấy trực tiếp trong capture (có số liệu/khôi phục lại được) và
  khớp với phân tích tĩnh đã ghi trong repo.
* **SUPPORTED HYPOTHESIS** — dữ liệu gợi ý nhưng chưa có đối chứng đủ để khẳng định.
* **UNKNOWN** — chưa có bằng chứng; không kết luận.

---

## 0. Nguồn, cách chạy lại

* Fixture: `usart2-decoder/fixtures/coldboot-60s-20261231.sr`
  (`fixtures/manifest.json` → kind `usart2-capture`, evidence `VERIFIED_RUNTIME`)
  * sha256 `208496bda11d4c8fc06d77f302a738a242a3bbfaf930e098b7fc383693e8f33f`,
    450 659 byte
  * 60.00 s @ 2 MS/s = 120 000 000 mẫu; ch0 = PA2 (MCU→DSP), ch1 = PA3 (DSP→MCU),
    57600 8N1; probe đã kẹp cố định trong suốt lần đo.
* Decoder: `usart2-decoder/boot_decode.py`
  ```bash
  python3 usart2-decoder/boot_decode.py \
      --sr usart2-decoder/fixtures/coldboot-60s-20261231.sr \
      --json /tmp/boot-summary.json --bank04 /tmp/bank04.bin
  ```
  (chỉ mở file để đọc; không có thao tác nào trên thiết bị)
* Regression test: `python-zac009/tests/test_boot_capture_regression.py`
  ```bash
  PYTHONPATH=python-zac009 python3 -m unittest \
      python-zac009/tests/test_boot_capture_regression.py -v
  ```
  16 test, chạy ~3 s trên capture gốc.
* `u2dec.py` được tối ưu tương đương (bit-for-bit): `load_sr` dùng
  `bytes.translate`, `decode_uart` dùng `bytes.find` để nhảy qua vùng idle. Output
  của đường mới và đường cũ **giống hệt** (diff 121 095 dòng `--show-bytes` = 0
  khác biệt), thời gian giải mã 60 s capture giảm từ ~50 s xuống ~3 s.

---

## 1. Timeline cold boot (1502 frame MCU→DSP, XOR OK 1502, 0 partial)

| # | Phase | n | t0 (s) | t1 (s) | chu kỳ median | Tĩnh tương ứng |
|---|---|---|---|---|---|---|
| 1 | `handshake_retry` | 196 | 4.9378 | 11.7730 | 35.053 ms | `FUN_08008cc4` resend group 4 `(block 0, rec 31)` flag=0 tới khi peer-ready |
| 2 | `mode_apply` (mode 0x04) | 3 | 12.0715 | 12.2545 | — | `FUN_0800a0c0` (gate r1 → r0 → gate r1) |
| 3 | `bulk_prologue` | 2 | 12.3398 | 12.3685 | — | `FUN_080089e0` bước 1–3, flag=1 |
| 4 | `bulk_sweep` | 360 | 12.3973 | 24.9814 | 35.053 ms | `FUN_080089e0` bước 4: 10 block × 36 record |
| 5 | `bulk_epilogue` | 1 | 25.0164 | 25.0164 | — | `FUN_080089e0` bước 5, flag=1 |
| 6 | `mode_apply` (mode 0x02) | 3 | 25.3036 | 25.4868 | — | `FUN_0800a0c0` lần 2 (đổi mode 0x04 → 0x02) |
| 7 | `steady_resend` | 937 | 25.5778 | 59.9768 | 36.755 ms | main loop resend `(9,0,1)` (G1) flag=0 |

Gaps > 60 ms (các lần duy nhất):

* **298.5 ms** sau frame 195 (`11.7730 → 12.0715`): hết retry, chờ peer-ready +
  delay của `08008cc4` rồi vào `0800a0c0`.
* **287.2 ms** sau frame 561 (`25.0164 → 25.3036`): hết bulk, tới lần `mode_apply` thứ hai.
* Các gap nhỏ trong hai cụm mode_apply: 97.8 / 85.2 ms (delay của `0800a0c0`),
  91.0 ms trước khi vào steady loop.

Chiều DSP→MCU (ch1): **1254 frame** + 1 frame bị cắt ở cuối capture (59.9855 s,
hết 60 s). Frame đầu tiên lúc **11.7760 s** — chỉ ~3 ms sau retry cuối (11.7730),
tức peer bật tiếng ngay khi handshake xong. Payload 17 byte đổi trạng thái rõ rệt:

| Era | n | t0 | t1 | Nội dung |
|---|---|---|---|---|
| `zero14` | 356 | 11.7760 | 25.5077 | byte 0–13 = 0x00, byte14 = 0x01, byte15 = status, byte16 = 0x5A |
| `data14` | 898 | 25.5996 | 59.9478 | byte 0–3 = 0x00, byte 4–13 **có giá trị biến thiên** (0..0x49), byte14 = 0x01, byte15 = status, byte16 = 0x5A |

Status (byte 15) luôn nằm trong `0x30..0x3F` ở cả hai era (đủ 16 giá trị, xoay
vòng, không thấy phụ thuộc rõ vào phase bên TX).

---

## 2. Bank04 — reconstruct từ 360 frame bulk

* 360 record = **block 0..9 × record 0..35**, đúng thứ tự truyền
  `(b,r)` tăng dần, không thiếu, không trùng; mỗi record 8 byte.
* Kích thước khôi phục: **2880 byte**.
* sha256 Bank04 (block-major, rec 0..35):
  `ad136ef3e73b0ef005a851f5d73f1456116a403ab9af01adae1e21f6786ca04c`

| block | sha256 (36 record) |
|---|---|
| 0 | `525e1d795e50e5d7b73eeb631e372294fdf254b70a0db6ebc4bc44823accb822` |
| 1 | `4ab567d03e2eb0ff32fd3c371a3f1f194da3ce9e984c7f87a21af3728a65d3f8` |
| 2 | `ee00338e5c3046f2fdbc46aa5adc6376efc99604d8f5c60bd6c2fb7450d580b7` |
| 3 | `3af0f23e83b34beb8ee998967b0ea24383e2bd03966f214f8eb07a7bd293b12c` |
| 4 | `c9b86f7cabc5254082c381c04e4bf1b0bd125f5c586a20d26e7b938746fe6b04` |
| 5 | `33ba7a0c73fcf99bc9dafe890726173912840e551b198b243ddd8ef8479871a2` |
| 6 | `a67ebbd2ed6e54a711277c967545ccc17f32e63f2d075d5d365bfddd0332a911` |
| 7 | `370ef0c241a3b6aa27da9b3d325b550e736891f3330b282a372af36b2baf297c` |
| 8 | `d5a76097d3fb1e5c22535fbd3615dcd1a5c8500f18aed856ef8fb3a3cafba76a` |
| 9 | `3d9ed147c8af364e11f35ef6636facb9c34a092e2d5d01c60a9e6e53593c8c48` |

Cấu trúc bên trong (đối chiếu `r00-r30-eq-analysis.md`):

* Block 0–7 và 9 **giống hệt nhau** trừ 2 record định danh: rec 33 (mask byte
  0x64 đặt lệch theo block) và rec 34 (byte block index 01..0a). Ví dụ rec 33:
  block0/7 `6400000000000000`, block1 `0064000000000000`, block4/5/6 `6464646464646464`…
* **Block 8 khác** gần như toàn bộ (35/36 record khác block 0) — đúng như tài liệu
  cũ gọi là H9 (EQ block 8 khác cả 9 block còn lại).
* Record 36 **không** được gửi trong bulk (`FUN_080089e0` chỉ vòng 0..0x23)
  → nội dung rec 36 của capture này là UNKNOWN (các backup 296 B có rec36 = `00×8`).

---

## 3. So sánh byte-by-byte với các backup HID/EEPROM hiện có

| Backup | Phạm vi | Khớp với Bank04 capture |
|---|---|---|
| `preset-mode4/bank-04.bin` (2960 B, snapshot mode 04) | 10 block × 37 rec | **359 / 360** record |
| `test-009-G0-20261223T142325Z/bank04_block7_before.bin` (296 B) | block 7 | **36 / 36** (rec36 = `00×8`) |
| `python-zac009/tests/fixtures/polarity-h3-block02-20261226.bin` (296 B) | block 2 | **36 / 36** |
| `python-zac009/export-01/bank-04.bin` (mode 02, 2960 B) | 10 × 37 rec | 39 / 360 (khác) |
| Flash template `0x0800C58E`… (10 × 296 B trong `flash_64k.bin`) | 10 × 37 rec | 19 / 360 |
| `export-01-records.json` (cùng dữ liệu với export-01) | 10 × 37 rec | 39 / 360 |

Khác biệt duy nhất với snapshot mode 04 là **block 7 record 33**:

```
preset-mode4 : 64 64 64 64 64 64 64 64
capture      : 64 00 00 00 00 00 00 00
```

HID readback block 7 ngày 2026-12-23 (`bank04_block7_before.bin`) lại có
`64 00 00 …` — tức **khớp capture**. Vậy snapshot `preset-mode4/bank-04.bin`
nhiều khả năng được lấy ở trạng thái rec33 block7 khác (hoặc đã bị sửa sau đó);
không kết luận thêm vì không có bằng chứng về thời điểm từng file.

Kết luận: Bank04 trong RAM lúc cold boot **là cấu hình mode 04** (khớp snapshot
mode-04 + block7 readback), **không** phải cấu hình mode 02 của export-01. Điều này
khớp với `G0[0] = 0x04` quan sát được trong capture (mục 4).

---

## 4. Giả thuyết G9 r0 = G0 và transition 0x04 → 0x02

Trong capture chỉ có 2 giá trị payload r0 được gửi:

| # | t (s) | payload | ngữ cảnh |
|---|---|---|---|
| 197 | 12.1693 | `04 00 03 00 00 00 00 00` | mode_apply lần 1 (boot, mode đang là 0x04) |
| 200 | 12.3685 | `04 00 03 00 00 00 00 00` | bulk_prologue, flag=1 |
| 563 | 25.4014 | `02 00 03 00 00 00 00 00` | mode_apply lần 2 — **mode vừa đổi 0x04 → 0x02** |

So sánh:

* `04 00 03 00 00 00 00 00` **chính là** G0 đọc qua USB `A2/09/02` trong
  `test-009-G0-20261223T142325Z/globals_before.json` (key `"02"`).
* Tĩnh: serializer `FUN_080098ec(9, 0, rec)` đọc `0x200019D8 + rec*8` (G0 = rec 0,
  G1 = rec 1, G2 = rec 2) → khớp 1-1.
* Byte 0 = `G0[0]` = mode (tĩnh: mode 0..5, main loop đổi mode qua A1 sub 02/09/0A).
  Byte 2 = `0x03` = flags (bit0 set sau boot, bit1 set theo status DSP — tĩnh),
  không đổi giữa hai lần mode_apply.

Thứ tự frame của mỗi lần mode_apply khớp đúng `FUN_0800a0c0`:

1. đóng gate `G1[6]=0` → gửi `(9,0,1)` → `00 00 19 00 00 32 00 00` (byte 6 = 0, byte 0 bị ép 0)
2. gửi `(9,0,0)` → G0
3. khôi phục gate → gửi `(9,0,1)` → `42 00 19 00 00 32 01 00`

Về nhãn "RCA → Bluetooth":

* Tài liệu repo ghi bench correlation: đơn vị từng đọc `G0[0]=0x04` khi nguồn
  Bluetooth **tắt** và `G0[0]=0x02` khi Bluetooth **đã kết nối** (không có mode
  switch chủ động) — `python-zac009/docs/input-source-analysis.md` §1.11
  ("documented bench correlation ... not a static fact").
  Tĩnh: mode 2 là mode duy nhất set PB9 (`bl 0x080066a8`, `0x0800A102`).
* **Capture không cho biết nguyên nhân chuyển mode** (không có kênh USB/panel/BT
  trong capture) — chỉ thấy kết quả: G0[0] 0x04 → 0x02 lúc 25.40 s, ngay sau khi
  bulk xong ~0.3 s.

---

## 5. G9 r1 (G1) và khác biệt trước/sau initialization

Giá trị G1 đầy đủ (gate mở): `42 00 19 00 00 32 01 00` — bằng G1 đọc qua USB
`A2/09/05` (`globals_before.json` key `"05"`).

Biến thể "đóng gate" (khi `G1[6] = 0`): `00 00 19 00 00 32 00 00`
— byte 6 = 0 và **byte 0 bị ép 0** (byte 1 vốn 0) — đúng luật tĩnh
`080099A0–080099AE` (gate=0 ⇒ byte 0 gửi xuống bị ép 0).

Toàn bộ G9 rec 1 (r1) ngoài steady loop — 6 frame (tổng 9 frame group 9 ngoài
steady nếu tính cả 3 frame r0: #197, #200, #563):

| # | t (s) | flag | payload | gate |
|---|---|---|---|---|
| 196 | 12.0715 | 0 | `00 00 19 00 00 32 00 00` | đóng |
| 198 | 12.2545 | 0 | `42 00 19 00 00 32 01 00` | mở |
| 199 | 12.3398 | 1 | `00 00 19 00 00 32 00 00` | đóng |
| 561 | 25.0164 | 1 | `42 00 19 00 00 32 01 00` | mở |
| 562 | 25.3036 | 0 | `00 00 19 00 00 32 00 00` | đóng |
| 564 | 25.4868 | 0 | `42 00 19 00 00 32 01 00` | mở |
| 565–1501 | 25.5778–59.9768 | 0 | `42 00 19 00 00 32 01 00` | mở (steady, 937 frame, 36.755 ms) |

Khác biệt trước / sau initialization:

* **Trước init (4.938 → 11.773 s)**: **không có** frame G9 nào — chỉ có 196×
  `group 4 (block 0, rec 31)` flag=0.
* **Lần đầu G9 r1** xuất hiện ở 12.0715 s, trong `mode_apply` (gate đóng),
  rồi 12.2545 (gate mở).
* **Trong bulk**: chỉ 2 frame r1 — mở đầu bằng gate đóng (199, flag=1) và kết
  thúc bằng gate mở (561, flag=1) — đúng bước 3 và bước 5 của `080089e0`.
* **Sau init ổn định**: r1 được main loop phát lại vô điều kiện mỗi 36.755 ms với
  flag=0, gate mở (937 lần).
* **G9 rec 2 (G2) không xuất hiện lần nào** trong capture này → chưa kiểm chứng
  được từ capture (tĩnh nói serializer có rec 2 = G2).

Ghi chú thêm: `G1[0:2] = 0x0042` = 66 — đúng bằng "max" tĩnh của trường u16 này
(default 0x003C = 60). Nhưng ngữ nghĩa (âm lượng?) **chưa** được xác nhận runtime.

---

## 6. Flag 0x00 vs 0x01 — bằng chứng và giới hạn

Quan sát trong capture:

* `flag = 0x01` xuất hiện ở **đúng 363 frame liên tiếp**, index 199…561:
  2 frame G9 prologue (199, 200) + 360 bulk + 1 frame G9 epilogue (561).
* `flag = 0x00` ở **1139 frame còn lại**: 196 retry, 2×3 mode_apply, 937 steady.

Tĩnh (VERIFIED_STATIC):

* byte 10 của frame `5A` = `RAM[0x200001C1]`, do serializer `FUN_080098ec` đọc.
* `FUN_080089e0`: set `0x200001C1 = 1` ở đầu bulk (bước 1) … clear ở cuối (bước 6).
* `FUN_0800a0c0` (mode apply) **không** set cờ này.
* Đường A1 ghi từ host: chỉ set cờ khi byte flag của frame host = 1 (`param_6`).
* `0x200001C0` là **cờ peer-ready khác** — không phải flag này.

Phân loại:

* **CONFIRMED**: phía MCU, flag = cờ `0x200001C1`; cờ bật suốt "cửa sổ bulk"
  từ prologue (sau khi mode-apply xong) tới hết epilogue, và tắt ở mọi frame còn lại.
* **UNKNOWN**: DSP hiểu flag này thế nào. Trong capture không có khác biệt phía
  DSP tương ứng (status vẫn 0x30–0x3F, nhịp RX ~37 ms ở cả hai chế độ flag; không
  có ACK/NACK riêng nào đi kèm flag=1).

Các khả năng **chỉ nêu để không quên, chưa chấm là đúng/sai** (không kết luận vì
không có bằng chứng phía peer): (a) "batch/bulk transaction đang diễn ra";
(b) "ghi kèm lưu bền"; (c) cờ "đang phát lại/đồng bộ lại"; (d) DSP có thể bỏ qua
payload khi flag=1 — chưa kiểm được từ capture này.

---

## 7. Phân loại kết luận

### CONFIRMED

1. Capture hợp lệ: 60.00 s @ 2 MS/s, sha256 `208496bd…8f33f`; 1502 frame TX
   (XOR OK 1502/1502, 0 partial), 1254 frame RX (marker 0x5A OK 1254/1254) + 1 RX
   bị cắt ở cuối capture.
2. Chuỗi 7 phase khớp 1-1 với các hàm tĩnh (`08008cc4` → `0800a0c0` → `080089e0`
   → `0800a0c0` → main loop).
3. Bank04 khôi phục đủ 360 record (block 0–9 × rec 0–35), đúng thứ tự, 2880 byte,
   sha256 `ad136ef3…6ca04c`.
4. Bank04 lúc boot = cấu hình mode 04: khớp 359/360 record với
   `preset-mode4/bank-04.bin` (chỉ khác block 7 rec 33), khớp 36/36 block 7 với HID
   readback 2026-12-23, khớp 36/36 block 2 với fixture polarity; khác rõ với
   export mode 02 (chỉ 39/360 trùng).
5. `G9 r0 = G0` (mode + flags), `G9 r1 = G1` (kể cả luật gate `G1[6]` ép byte 0 = 0).
6. `G0[0]` đổi `0x04` → `0x02` tại 25.4014 s trong lần mode_apply thứ hai; các byte
   khác của G0 giữ nguyên (`03 00 …`).
7. Flag = 1 đúng trong cửa sổ bulk (index 199–561, 363 frame), flag = 0 ở 1139
   frame còn lại; khớp biến `0x200001C1` của firmware.
8. Steady loop: 937 frame G9 r1 `42 00 19 00 00 32 01 00` flag=0, chu kỳ 36.755 ms.
9. Chuyển trạng thái RX: era `zero14` (356 frame, tới 25.5077) → `data14`
   (898 frame, từ 25.5996), byte14 = 0x01 cố định, byte16 = 0x5A, status 0x30–0x3F.

### SUPPORTED HYPOTHESIS

1. Nhãn mode: `0x04` = nguồn RCA / BT tắt, `0x02` = Bluetooth (bench correlation
   trong tài liệu + tĩnh mode 2 là mode duy nhất set PB9). Capture không chứng minh nhãn.
2. Lần chuyển mode lúc 25.40 s do một sự kiện ngoài (PB8/PB9 thay đổi) — capture
   không có kênh nào khác nên không xác định được nguyên nhân.
3. Chuyển `zero14 → data14` liên quan đến việc đã sang mode 2 (dữ liệu DSP báo
   bắt đầu có giá trị khi ở mode 2) — mới là tương quan thời gian.
4. Các field biến thiên byte 4–13 trong era `data14` là giá trị mức/trạng thái
   (levels/meters); 3 nhóm 4/4 byte giống nhau ≈ giá trị mẫu cùng nguồn.
5. `G1[0:2] = 0x0042` (66) là âm lượng và đang ở mức max (tĩnh: default 60, max 66).

### UNKNOWN

1. DSP dùng flag (byte 10) vào việc gì.
2. Nội dung G9 rec 2 (G2) — không xuất hiện trong capture này.
3. Nội dung record 36 của Bank04 — bulk chỉ gửi 0..0x23.
4. Ý nghĩa status nibble 0x30–0x3F và các field 4–13 (giá trị nào = gì).
5. Nguyên nhân sự kiện chuyển mode lúc ~25.4 s.
6. Vì sao snapshot `preset-mode4/bank-04.bin` khác capture đúng 1 record
   (block 7 rec 33) trong khi HID block-7 readback lại khớp capture.
7. Mọi phản ứng phía DSP đối với việc mở/đóng gate `G1[6]` và với `mode_apply`.

---

## 8. Giới hạn & việc muốn kết luận chắc hơn (cần thao tác phần cứng — chưa làm)

* Một thiết bị, một lần cold boot, fw `MLPH-EV1.03`; chưa có capture lặp lại.
* Muốn xác nhận nhãn mode 4/2: cần một capture có chủ đích khi bật/tắt nguồn BT và
  khi press nút nguồn — chỉ làm khi chủ máy đồng ý (không thuộc phạm vi lần này).
* Muốn xác nhận ý nghĩa flag: cần capture tại một lần ghi A1 live (host USB) có
  flag byte = 1 (theo tĩnh: `0x0800A4A4` bật cờ cho một record đơn), rồi so phản
  hồi DSP — vẫn là quan sát thụ động, không inject.
* Muốn có rec36 / G9 r2: cần một capture kết thúc sớm hơn (bulk bị ngắt) hoặc bắt
  được lúc USB đọc G2.

## 9. Artifact sinh ra

* `usart2-decoder/boot_decode.py` — decoder offline + phân loại phase + khôi phục
  Bank04 (CLI: `--sr`, `--json`, `--bank04`, `--quiet`).
* `python-zac009/tests/test_boot_capture_regression.py` — 16 test regression trên
  capture gốc.
* `usart2-decoder/fixtures/coldboot-60s-20261231.sr` — capture gốc (đăng ký trong
  `fixtures/manifest.json`).
* `usart2-decoder/u2dec.py` — tối ưu tốc độ (tương đương bit-for-bit).
