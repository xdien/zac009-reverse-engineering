# ZAC-009 (MLPH-EV1.03) — r34/r35: đánh giá giả thuyết (compressor / limiter / delay / phase / khác)

Chỉ tĩnh/offline. Nguồn: `input/flash_64k.bin` (`97a5085c…b2386`),
`verified-run/evidence/listing.tsv` (`1deaab52…6819`), decompiled
`080098ec.c`, `0800a1a0.c`, `0800aaa4.c`, `0800802c.c`;
`r31-analysis.md`, `r32-analysis.md`, `r33-write-analysis.md`,
`r34-r35-analysis.md`, `r34-r35-delay-phase.md`, `bank03-analysis.md`,
`python-zac009/export-01/`, `preset-mode4/`;
và đối chiếu CHS DCP680 (`/home/xdien/zac-chs-re-ghidra/`, xem `dsp-schema-compare.md`).

Mức tin cậy: **verified (static)** / **unverified (data-based)** / **unverified (peer)**.

---

## 0. Dữ liệu gốc đã kiểm lại bằng `paramap_dump.py`

| Nguồn | r34 (`+0x110`, 8B) | r35 (`+0x118`, 8B) |
|---|---|---|
| Template Bank04 block0 (`0x0800C58E+block*0x128`) | `01 00 38 00 F4 01 01 00` = `[1, 56, 500, 1, 0]` | `A4 01 38 00 F4 01 00 00` = `[420, 56, 500, 0, 0]` |
| Template Bank04 block9 | `04 00 38 00 F4 01 01 00` | `A4 01 38 00 F4 01 00 00` |
| mode02 export H1..H10 | id `01..06`, `56,500,1,0` | `420,56,500,0,0` (H1..H8), form B `00 00 01 00 00 00 00 01` (H9,H10) |
| mode04 preset H1..H10 | id `01..06`, `56,500,1,0` | `420,56,500,0,dd`, dd=1 (H1..H8,H10), dd=0 (H9) |
| Bank03 template (5 block) | `20 03 38 00 F4 01 00 00` = `[800, 56, 500, 0, 0]` | `20 20 20 20 20 20 20 00` (7 space + NUL = chuỗi tên) |

Biến thiên duy nhất: `r34[0:2]` (id 1..6), `r35[7]` (`dd` 0/1), form A/B, và `800` (Bank03).
Các hằng `56`, `500` xuất hiện ở **mọi** block/mọi nguồn ⇒ là hằng của khuôn record,
không phải giá trị cân chỉnh theo kênh. **verified (static) cho byte; unverified (data-based) cho ý nghĩa.**

---

## 1. Bằng chứng phía MCU (ZAC firmware)

| Kiểm tra | Kết quả | Tin cậy |
|---|---|---|
| Consumer đọc/ghi field r34/r35 | Không có instruction nào đọc/so sánh/scale/clamp field trong `0x110..0x11F`; chỉ copy raw (USB A1/A2, EEPROM, template) và `080098EC(4,block,rec)` gửi 8 byte thô | verified |
| Immediates `0x38` (56), `0x1F4` (500), `0x1A4` (420), `0x320` (800) | `0x1A4` = **0 hit**; `0x38` = 28 hit nhưng toàn `[sp,#0x38]`/`add r0,sp,#0x38` (stack offset runtime), `0x1F4` = 2 hit (hằng busyloop 500 ở `08008834`, `0800C230`), `0x320` = 2 hit (offset EEPROM `0x320` ở `08006BC4`) | verified |
| Hằng `48000`/`0xBB80` | 0 hit (immediate và literal trong flash) | verified |
| Hằng `343`/`344`/`340` (tốc độ âm) | 0 hit immediate; `0x157` chỉ gặp 1 lần trong dữ liệu (không phải code dùng làm hằng); không có bảng tra thời gian/delay | verified |
| Chuỗi `delay`, `phase`, `distance`, `time`, `compressor`, `limiter`, `threshold`, `attack`, `release`, `ratio` | Không có printable string nào trong `flash_64k.bin` | verified |
| `r34[0:2]` id 1..6 | Không được MCU đọc; id lặp (H1..H4 = 1..4 rồi H5..H8 = 1..4) | verified (data) |
| `dd` r35[7] | Đổi theo preset (mode02: 0×8,1,1; mode04: 1×8,0,1; template 0) — không phải hằng phần cứng | verified (data) |
| Form B `00 00 01 00 00 00 00 01` | Chỉ mode02 H9,H10 (2 output sub) | verified (data) |
| Panel UART1 sub delay/phase | Không có (xem `usart1-command-map.md`) | verified |

Kết luận MCU: **r34/r35 là opaque pass-through**; mọi giả thuyết về ngữ nghĩa chỉ có thể
đến từ (a) dữ liệu, (b) quan sát âm thanh (unverified data-based), (c) ứng dụng CHS
DCP680 (unverified peer, cùng họ sản phẩm).

---

## 2. Đánh giá từng giả thuyết (không thiên vị)

Ký hiệu: **Bác** = có bằng chứng chống; **Khả dĩ** = không có bằng chứng chống nhưng
cũng không có bằng chứng ủng hộ; **Ủng hộ yếu** = có bằng chứng gián tiếp.

### H1 — Compressor (threshold / ratio / attack / release)

* Nếu r34/r35 chứa compressor: cần ≥ 3–4 tham số có đơn vị khác nhau (dB, tỉ số, ms).
* Dữ liệu: `56` và `500` giống nhau ở r34/r35 và Bank03; `420` chỉ ở r35; `id` 1..6.
  Không có field nào biến thiên theo kênh một cách có ý nghĩa (trừ `dd`).
* MCU: không có consumer/clamp/scale, không hằng `threshold/attack/release/ratio`.
* CHS DCP680: chuỗi bảng in có `Threshold`, `Attach` (nhiều khả năng là Attack),
  `Release`, `Args`, `Report` ⇒ họ CHS **có** khái niệm limiter/compressor; nhưng trong
  struct 288 byte của DCP, các field tương ứng không được gán tên tường minh (xem
  `dsp-schema-compare.md` §4).
* **Kết luận**: **Khả dĩ nhưng chưa có bằng chứng**. Không bị bác (vì không có consumer
  để bác), nhưng không ủng hộ: `56/500` hằng và `420` hằng không giống 4 tham số độc
  lập; `id` 1..6 không giống threshold/ratio. Muốn chốt: firmware DSP hoặc capture
  USART2 group 4 + thay đổi preset.

### H2 — Limiter (threshold / attack / release)

* Tương tự H1 nhưng ít tham số hơn (3). `420` + `56` + `500` có thể là 3 tham số?
  Không có đơn vị/không có logic (threshold thường âm dB, attack/release ms).
* Không có hằng/chuỗi limiter trong MCU. DCP680 có `Threshold/Attach/Release` trong
  bảng in (xem H1).
* **Kết luận**: **Khả dĩ yếu**, không hơn H1; chưa đủ bằng chứng.

### H3 — Delay (mẫu / ms / cm)

* Số học thuần (không phải bằng chứng):
  `56 = 1.167 ms @48k` (0.40 m); `420 = 8.75 ms` (3.00 m); `500 = 10.42 ms` (3.57 m);
  `800 = 16.67 ms` (5.72 m); theo cm: 56 cm, 420 cm, 500 cm, 800 cm (đều tròn);
  theo 0.1 ms: 5.6, 42, 50, 80 ms (420/500/800 tròn, 56 không).
  Không có công thức nào khớp *tất cả* các giá trị. (`r34-r35-delay-phase.md` §2.1)
* MCU: không hằng `48000`, `343`, `344`, `340`; không consumer; không scale ×48/÷48.
  **Bác** giả thuyết "MCU tính delay" (nếu có thì peer DSP tính).
* Dữ liệu: `420` và `56` cùng xuất hiện trong **cùng một object** của DCP680
  (`Level_Delay_Dlg` data block: `0x1E6E=420`, `0x1E70=56`, `0x1E72=100`, `0x1E76=300`,
  `0x1E78=56`, `0x1E7A=100`, `0x1E84=0x50=80`; xem `dsp-schema-compare.md` §3) —
  **Ủng hộ yếu** (circumstantial) rằng 420/56 là hằng trong hộp thoại "Level/Delay"
  của họ CHS. Tuy nhiên không chứng minh vị trí trong record ZAC hay đơn vị.
* `800` (Bank03) xuất hiện trên cùng field thứ 3 (`+0x110`) thay cho id/420; nếu là delay
  thì Bank03 dùng 800 còn Bank04 dùng 420 — nhưng Bank03 không được gửi DSP (xem
  `bank03-condition-g0.md`).
* **Kết luận**: **Khả dĩ (còn mở)**; có ủng hộ yếu từ DCP680; không thể chốt đơn vị.
  **unverified (data-based/peer)**.

### H4 — Phase (invert / degrees)

* Ứng viên `dd` (r35[7], 0/1) hoặc `id`.
* Quan sát âm thanh mode04: H1/H3 Left, H2/H4/H10 Right, H5–H8 both, H9 both bass.
  `dd` = 1 cho H1 (Left) và H2 (Right) ⇒ không phân biệt L/R; H9 `dd=0` vẫn nghe cả
  hai phía bass; mode02 dd=0 vẫn có output phát. ⇒ `dd` không phải đảo pha L/R đơn
  giản (khớp `r33` lane parity hơn — xem `r34-r35-delay-phase.md` §4).
* Không có instruction `neg`/`xor 0x80`/mask trên r34/r35. `r34 id` 1..6 lặp
  (H1..H4=1..4, H5..H8=1..4) không duy nhất kênh.
* **Kết luận**: **Không được chứng minh**; `dd` có thể là cờ cấu hình (bật/tắt một
  tính năng nào đó) chứ không phải phase đảo; **unverified**.

### H5 — Speaker / channel type id

* `r34[0:2]` = 1..6 lặp theo nhóm 4 (H1‑4, H5‑8) và khác ở H9=6, H10=5.
  Giá trị nhỏ, lặp, ổn định theo preset/mode ⇒ **Khả dĩ** là "speaker/type id" hoặc
  "preset/output group id".
* DCP680: field `EQn Type`, `LPF_Type/HPF_Type`; không thấy field "speaker type".
  `r34 id` không tương quan với r32 filter type (r32 luôn 1/3).
* **Kết luận**: **Khả dĩ (chưa chốt)**; không có consumer để kiểm.

### H6 — Preset / EQ type / misc

* `id` không đổi giữa mode02 và mode04 (template/2 mode cùng id) ⇒ không phải mode index;
  lặp theo 4 gợi ý "nhóm 4 output" (H1-4, H5-8) hơn là EQ type.
* `56/500` hằng ở mọi block ⇒ có thể là "hệ số/phiên bản khuôn record" hoặc đơn vị cố định.
* **Kết luận**: **Khả dĩ**, không có bằng chứng.

### H7 — "Opaque/legacy" (không dùng, chỉ pass-through)

* MCU không có consumer; Bank03 (dùng cùng layout) không được gửi USART2; `dd` và id
  có biến thiên theo preset nên dữ liệu *có* được ai đó ghi (tool CHS qua USB hoặc preset
  writer); DSP có thể đọc từ group 4.
* **Kết luận**: **Khả dĩ** ở phía MCU (opaque); phía DSP **unverified (peer)**.

---

## 3. Bảng tổng hợp

| Giả thuyết | Bằng chứng chống | Bằng chứng ủng hộ | Kết luận |
|---|---|---|---|
| H1 compressor | 56/500 hằng; không consumer; không hằng/chuỗi | DCP có Threshold/Attach/Release (không cùng vị trí) | **khả dĩ yếu / chưa chứng minh** |
| H2 limiter | như H1; 420 hằng; không đơn vị | DCP có Threshold/Attack/Release | **khả dĩ yếu** |
| H3 delay | MCU không hằng 48k/343/344; không công thức khớp tất cả | số học tròn cm/ms; DCP `Level_Delay_Dlg` có 420 & 56; chuỗi `%0.0fCM/%0.1fms/%dms` | **khả dĩ (mở), unverified data/peer** |
| H4 phase | `dd` không tách L/R; `id` lặp; không consumer/mask | `dd` biến thiên theo preset (mode02 vs mode04) | **không chứng minh** |
| H5 speaker/type id | `id` lặp, không duy nhất kênh | id 1..6 ổn định; khác H9/H10 | **khả dĩ** |
| H6 preset/EQ type | id không đổi theo mode/EQ | — | **khả dĩ yếu** |
| H7 opaque/pass-through | — (MCU đúng là opaque) | không consumer; Bank03 không gửi DSP | **khả dĩ (MCU); DSP unverified** |

---

## 4. Cần gì để chốt

1. **Capture USART2** trong lúc đổi preset / đổi tham số (dùng `usart2-decoder/`):
   xem group 4 block/record nào thay đổi, và giá trị gửi đi (raw 8 byte).
   Điều này xác nhận đường truyền, không xác nhận ngữ nghĩa DSP.
2. **Firmware/khai thác phía DSP** hoặc app CHS có bảng map record (DCP680 là ứng dụng
   cùng họ nhưng cần tìm đúng hàm parse record → tên field).
3. **Quan sát âm thanh có kiểm soát** (chỉ khi có thiết bị, ngoài phạm vi offline này):
   thay đổi từng field (qua USB A1 group 4 record 0x22/0x23) rồi đo; không thuộc phạm vi
   tài liệu này.
4. Không kết luận vượt bằng chứng; hiện **không thể chốt** delay/phase/compressor.

---

## 5. Script

`r3435_scan.py` (immediate/literal/string scan; output `r3435_scan.out`),
`paramap_dump.py` (dữ liệu 3 nguồn), `r34_*.py`/`r35_*.py` (báo cáo trước — không chạy lại).

---

## 6. Cập nhật 2026-12-23 — đối chiếu DCP680 (không thay đổi hypothesis)

Xem `dcp680-zac-r31-r35-compare.md`. DCP680 296B r31..r36 và ZAC Bank04 r31..r36 có
schema/kích thước tương đồng: r31 byte 0–5 (`01 00 58 02 00 00`), r32 8B, r34 4×u16
(DCP 300,56,100,1 vs ZAC id,56,500,1), r35 3×u16+2B (DCP 420,56,100 vs ZAC 420,56,500),
r36 name 8B. Tuy nhiên đây là **schema similarity**, không chứng minh ngữ nghĩa
delay/phase/compressor; các giả thuyết cũ giữ nguyên mức **unverified-data**.
DCP680 296B chỉ dùng 9 EQ band (r00–r08), r09–r30 trống; ZAC Bank04 dùng 31 band.
