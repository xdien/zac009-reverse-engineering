# ZAC-009 (MLPH-EV1.03) — r34/r35: delay & phase (bổ sung sau phân tích Bank 03)

Phạm vi: **chỉ tĩnh/offline** (file local; không USB/UART/EEPROM). Tài liệu này bổ sung cho
`r34-r35-analysis.md` (đã có bảng field layout, 3 nguồn, xrefs, giới hạn). Nguồn/hash giống
`bank03-analysis.md`: `input/flash_64k.bin` (`97a5085c…b2386`), `listing.tsv` (`1deaab52…6819`),
`python-zac009/export-01/bank-04.bin` (mode 02), `preset-mode4/bank-04.bin` (mode 04),
template Bank04 `0x0800C58E+i*0x128`, template Bank03 `0x0800D23E`/`0x0800D11E`.

Quy ước tin cậy: **verified (static)** = thấy trong instruction/byte; **unverified
(data-based)** = suy từ dữ liệu/quan sát; **unverified (peer)** = cần firmware/khai thác DSP.

---

## 1. Kết luận ngắn

1. **Không có consumer/clamp/scale/lookup nào cho r34/r35 trong MCU** (verified static, đã
   nêu trong `r34-r35-analysis.md`; kiểm lại: r34 = 0x110..0x117, r35 = 0x118..0x11F; không
   displacement/fixed offset nào đọc/ghi hai record này ngoài copy raw USB/EEPROM/template/
   USART2).
2. **Không có hằng/chuỗi delay/phase**: không `48000`/`0xBB80`, không `343`/`0x157`, không
   `delay`, `phase`, `distance`, `time`; không bảng tra; không công thức ×48/÷48/×343.
   **verified (static)** (quét listing + printable strings trong flash: 0 hit liên quan).
3. **Panel UART1 (`0800AAA4`) không có subcommand delay/phase**: chỉ chạm `r31+2`
   (`+0xFA`, volume/level, ×10/÷10/±1 clamp 0..600), G0/G1/G2, mode, preset. Không sub nào
   đọc/ghi 0x110..0x11F. **verified (static)**. (Lưu ý bug vòng lặp sub−0x0B ở
   `bank03-analysis.md` §4.5; không liên quan delay/phase.)
4. **Dữ liệu mới từ Bank 03**: record 0x110 của Bank 03 template =
   `20 03 38 00 f4 01 00 00` = **`[800, 56, 500, 0, 0]`** (mọi block). Do đó:
   - `56`/`500` xuất hiện cả Bank 03 lẫn Bank 04 ⇒ tiếp tục là **hằng của khuôn record**
     (không phải giá trị cân chỉnh theo kênh).
   - `800` là giá trị thứ ba cùng chỗ với `420`/`id` (Bank04 r34/r35) nhưng **chỉ tồn tại
     trong template Bank 03**, không consumer ⇒ **unverified (data-based)**; không đủ gọi
     delay.
5. **Phase**: không có trường nào được chứng minh là phase/đảo pha. Ứng viên `dd` (r35 byte7)
   và `r34 id` không tương quan với quan sát Left/Right mới. Không có đảo dấu/bit mask nào
   cho r34/r35 trong code. **unverified (peer)**.
6. **Quan sát mode 04 mới** (H1/H3 Left; H2/H4/H10 Right; H5–H8 both; H9 both bass):
   - Left/Right của các block single-lane khớp **lane parity của r33** (lane 0,2 → Left;
     lane 1,3,5 → Right trong snapshot này) — **unverified (data-based)**.
   - H5–H8 both khớp r33 all-lane `100`.
   - H9 bass khớp **EQ r00–r30 của H9**: hầu hết band 9..30 (≥160 Hz) gain `480` (riêng
     band 10 = 200 Hz gain `510`) so với 600 (=0 dB?)
     → cắt −12 dB ở dải cao (nếu thang 0.1 dB) — **unverified (data-based)**; `r34 id=6`,
     `r35 dd=0` là điểm khác biệt nhưng chưa chứng minh nhân quả.
   - `dd` không phân biệt Left/Right: H1/H2 đều `dd=1` nhưng khác phía; H9 `dd=0` nhưng
     vẫn nghe cả hai phía bass.

---

## 2. Các giá trị “delay-like” quan sát được (chỉ dữ liệu)

| Nguồn | Record/vị trí | Giá trị u16 LE | Ghi chú |
|---|---|---|---|
| Bank04 r34 (+0x110) | byte 0..1 | `id` 1..6 (mode02/04), template `1,2,3,4,5,6,1,2,3,4` | Không đổi theo mode; r34-lặp H1–H4,H5–H8 |
| Bank04 r34 (+0x112,+0x114) | byte 2..5 | `56` (`0x0038`), `500` (`0x01F4`) | Không đổi mọi block/mọi nguồn |
| Bank04 r35 (+0x118) dạng A | byte 0..1 | `420` (`0x01A4`) | Không đổi mọi block dạng A |
| Bank04 r35 dạng A | byte 2..5 | `56`, `500` | Trùng r34 |
| Bank04 r35 dạng B | byte 0..7 | `00 00 01 00 00 00 00 01` = `[0,1,0,0,1]` | Chỉ mode02 H9,H10 |
| Bank04 r35 byte 7 | `dd` | mode02: `0×8,1,1`; mode04: `1×8,0,1`; template 0 | Không phải Left/Right |
| **Bank03 r34 (+0x110)** | byte 0..5 | **`800` (`0x0320`), `56`, `500`** | Mọi block Bank03; **mới** |
| Bank03 r35 (+0x118) | 8 byte | `20 20 20 20 20 20 20 00` | Đệm/name, không phải dạng A/B |

### 2.1 Ứng viên số học (unverified data-based)

Chỉ tính để tham khảo, không phải kết luận:

| Giả thuyết đơn vị | 56 | 420 | 500 | 800 |
|---|---:|---:|---:|---:|
| mẫu @48 kHz, c=343 m/s | 1.167 ms → 0.400 m | 8.750 ms → 3.001 m | 10.417 ms → 3.573 m | 16.667 ms → 5.717 m |
| mẫu @44.1 kHz | 1.270 ms → 0.436 m | 9.524 ms → 3.267 m | 11.338 ms → 3.889 m | 18.141 ms → 6.222 m |
| cm | 0.56 m | 4.20 m | 5.00 m | 8.00 m |
| 0.1 ms | 5.6 ms | 42.0 ms | 50.0 ms | 80.0 ms |

- 56/420 tròn theo m@48k (0.40 m / 3.00 m) và 420/500/800 tròn theo cm hoặc 0.1 ms; không
  giả thuyết nào khớp tất cả (56 không tròn theo cm/0.1ms; 800 không tròn theo mét).
- Vì **không có consumer/công thức/hằng số trong firmware** và không có firmware peer,
  không thể chọn đơn vị. Kết luận: **unverified (data-based)** cho ý nghĩa số học,
  **unverified (peer)** cho đơn vị thật.

---

## 3. Phase: ứng viên và đối chiếu

| Ứng viên | Dữ liệu | Kết luận |
|---|---|---|
| `dd` (r35 byte7) | mode02 = 0 (8 block) + 1 (H9,H10 form B); mode04 = 1 (9 block trừ H9=0); template = 0; không phân biệt L/R (H1/H2 khác phía đều 1; H9=0 vẫn cả hai phía bass) | **không chứng minh** phase (unverified data-based/peer) |
| `r34 id` (u16) | 1..6; không duy nhất kênh (1..4 lặp), không đổi theo mode; H7/H8 mode04 khác duy nhất byte 0x110 (id 3 vs 4) nhưng H8 vốn được xem là sub/full? — không ổn định | **không chứng minh** phase (unverified) |
| `r35` byte 6 | Luôn 0 | Không có thông tin |
| Form B | `00 00 01 00 00 00 00 01` chỉ ở mode02 H9/H10 (đúng 2 kênh sub) | Có thể là trạng thái “không có giá trị delay/đã tắt”; **không phải phase** (unverified) |
| `r31[6]` | Chỉ 1 mẫu mode02 H1=1 (H1[0]=0) | Không kết luận |

- Không có instruction `neg`/`xor 0x80`/mask nào trên 2 byte cuối r34/r35 hay bất kỳ field
  nào; không có bảng polarity. **verified (static): không có consumer phase trong MCU**.

---

## 4. Quan sát mode 04 mới vs dữ liệu preset

Quan sát người dùng (mode 04 sau khi switch từ 02):
- H1/H3 nhận Left; H2/H4/H10 nhận Right; H5–H8 nhận cả hai; H9 nhận cả hai ở dải bass.

Bảng dữ liệu (`preset-mode4/bank-04.bin`; lanes = r33 8 byte, mỗi byte 100 = lane bật):

| Block | Quan sát | r31[0] | r32 (u16×4) | r33 lanes bật | r34 (u16×4) | r35 (hex) | EQ r00–r30 |
|---:|---|---:|---|---|---|---|---|
| H1 | Left | 1 | (60,256,16000,256) | [0] | (1,56,500,1) | A dd=1 | giống H5–H8,H10 |
| H2 | Right | 1 | (60,256,16000,256) | [1] | (2,56,500,1) | A dd=1 | giống H5–H8,H10 |
| H3 | Left | 1 | (60,256,16000,256) | [2] | (3,56,500,1) | A dd=1 | giống H5–H8,H10 |
| H4 | Right | 1 | (60,256,16000,256) | [3] | (4,56,500,1) | A dd=1 | giống H5–H8,H10 |
| H5 | both | 1 | (60,256,16000,256) | 0..7 | (1,56,500,1) | A dd=1 | base |
| H6 | both | 1 | (60,256,16000,256) | 0..7 | (2,56,500,1) | A dd=1 | base |
| H7 | both | 1 | (60,256,16000,256) | 0..7 | (3,56,500,1) | A dd=1 | base |
| H8 | both | 1 | (60,256,16000,256) | 0..7 | (4,56,500,1) | A dd=1 | base |
| H9 | both, bass | 1 | (20,768,20000,768) | 0..7 | (6,56,500,1) | A dd=0 | **khác biệt** (band 9..30 đa số gain 480; band10=510) |
| H10 | Right | 1 | (60,256,16000,256) | [5] | (5,56,500,1) | A dd=1 | giống H5–H8 |

Nhận xét (mức **unverified (data-based)** trừ khi ghi rõ):

1. **Left/Right** khớp `r33` lane parity cho các block 1 lane:
   - H1 lane0 → Left; H3 lane2 → Left (chẵn)
   - H2 lane1 → Right; H4 lane3 → Right; H10 lane5 → Right (lẻ)
   - 5/5 block single-lane khớp; H5–H8 và H9 all-lane → both (H9 thêm giới hạn bass).
   ⇒ `r33` là ứng viên mạnh cho routing L/R; **không** phải r34/r35.
2. **H9 bass**: EQ r00–r30 của H9 có các band 9..30 (freq ≥160 Hz, gồm 20 kHz) phần lớn
   gain 480 (riêng band 10 = 200 Hz gain 510) so với 600 ở template/đa số block khác. Nếu 600=0 dB, 480=−12 dB (theo
   `r00-r30-eq-analysis.md`, unverified data-based) thì H9 bị cắt dải cao mạnh → khớp
   quan sát “bass”. `r32` H9 LPF=20000 Hz không giải thích cận trên ~250 Hz; r34 id=6,
   r35 dd=0 là khác biệt riêng của H9 nhưng không có consumer MCU chứng minh.
3. **H10 Right**: r33 lane5 (lẻ → Right) khớp; H10 khác H8 ở r33 lane và r34 id (5 vs 4);
   không có field delay/phase.
4. **`dd` không phải L/R polarity**: H1/H2 khác phía nhưng cùng dd=1; H9=0 vẫn cả hai phía;
   mode02 dd=0 vẫn có H3 phát. **unverified** cho mọi ngữ nghĩa phase.
5. **H9 mode02 form B** (dd=1) vs **mode04 form A** (dd=0) cho thấy `dd` đổi theo preset,
   không phải hằng phần cứng; nhưng không đủ gọi là delay/phase.

---

## 5. Liên hệ Bank 03 r34 (mới) và câu hỏi delay/phase

- Bank 03 template 0x110 = `[800, 56, 500, 0, 0]`; ở code chỉ được copy raw (A1/A2/EEPROM,
  USART2 bị loại với group 3). **Không có consumer** ⇒ không thể nói `800` là delay, phase,
  hay hệ số gì. Nếu áp giả thuyết “mẫu @48k/343 m/s” thì 800 tương đương 16.67 ms / 5.72 m;
  nếu theo cm thì 8.00 m; nếu 0.1 ms thì 80.0 ms. Không có lý do chọn một cái.
- Cùng vậy, `420` ở Bank 04 r35, `56`, `500` không có trong code xử lý; mọi diễn giải đơn
  vị/ý nghĩa chỉ là **unverified (data-based)** và cần **unverified (peer)** để chốt.
- **Kết quả mới chủ yếu là âm tính**: không có sub UART1 delay/phase; không có consumer
  r34/r35; không có hằng số liên quan; Bank03 cũng không có record dạng 420/56/500 ở
  0x118 (chỉ có đệm).

---

## 6. Việc chưa xác minh / cách xác minh sau (không thực hiện ở đây)

- Cần firmware phía DSP hoặc capture USART2/USART1 để biết DSP có diễn giải r34/r35/800/420
  hay không và có nhận frame group 03 từ nguồn khác MCU không.
- Cần EEPROM dump (slot 0..6) để xem Bank03 EEPROM và các giá trị preset thực tế; không có
  trong workspace.
- Cần đo thực nghiệm mode04 với từng kênh (đã có quan sát thô) để kiểm chứng lane parity /
  H9 EQ; không dùng lệnh trong môi trường phân tích tĩnh này.

---

## 7. Script áp dụng

`r34-r35-analysis.md` liệt kê script cũ; lần bổ sung này chạy thêm:
`b3_mode4_table.py`, `b3_eq_mode4.py`, `b3_h9eq.py` (chỉ đọc file local, không thiết bị).
