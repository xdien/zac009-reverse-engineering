# ZAC-009 — Experimental Test Plan (8 tests, PREPARATION ONLY)

> **Trạng thái: `PREPARATION_ONLY_NOT_EXECUTED`.** Tài liệu này chỉ chuẩn bị kế
> hoạch cho tương lai. **Không có lệnh nào được gửi tới thiết bị thật**, không mở
> USB HID/serial. Dry-run trên `MockDsp` chỉ là mô phỏng giao thức/trạng thái,
> **không phải bằng chứng DSP xử lý âm thanh**. Không có kết quả thực nghiệm nào
> được tạo trong tài liệu này.

Nguồn máy đọc: `python-zac009/zac009_sdk/experiments.py` (`build_plan()`,
`validate_plan()`); test offline: `tests/test_experiments.py`.
Mọi giá trị raw/offset lấy từ baseline thật `preset-mode4/bank-04.bin` (mode 04),
block 7 (0-based) = H8.

## Baseline chung

| Thuộc tính | Giá trị |
|---|---|
| File baseline | `preset-mode4/bank-04.bin` (2960 B, mode 04) |
| Bank SHA-256 | `7f615bd046db2df4b8924eb261c8304f2520ea84a137afb828f38d9df1571a0e` |
| Block index | `7` (H8), block offset trong bank `2072` = `0x818` |
| Block SHA-256 | `f30966f5e5d9430b8771fd635a894e24b58f59d2541fc679058fbc5705ba13e4` |
| r31 (`block+0xF8=248`) | `0100580200000006` — SHA-256 `40d5c03facb64bd38cb33454a0dd55bf97d7e1981d53c946a8c4bd0b0ef001b0` |
| r32 (`block+0x100=256`) | `3c000001803e0001` — SHA-256 `a197990a8997d517690641c1dc87b8af00010212e464ef8080c764a547bf32de` |
| r33 (`block+0x108=264`) | `6464646464646464` — SHA-256 `b32914cd620087fa50645bbba8268fc3bc9d92aeb427bc6b985477b9b4a65830` |
| band 18 (`block+0x90=144`) | `e204580200000000` — SHA-256 `b4abbd637977687f0a92056f29eff2b1f042527dd8daf6df490a3f38ebe8349b` |
| band 20 (`block+0xA0=160`) | `d007580270000000` — SHA-256 `221f5a5e6b44a61b123ab2a3960005871db19e097322512fcdf897747aab9329` |

Ghi chú tin cậy: layout record/offset là **verified-static**; đơn vị/ngữ nghĩa
âm thanh (gain dB, time ms, Q, lane L/R, r31 polarity/eq_on/eq_preset) là
**unverified-peer** hoặc **unverified-data** (xem `parameter-map.json`). Mọi
write phải qua Experimental Mode (`experimental=True`) + risk acknowledgement +
Safety Layer; rollback dùng backup SHA-256 và readback/diff. Không có test nào
được chạy live.

Quy ước chung cho mỗi test:
- Baseline record/block/bank ở trên; mọi diff ghi offset trong record (0..7) và
  offset trong block (`record_index*8 + record_offset`).
- Verification chung: backup toàn Bank04 + G0/G1/G2 → ghi đúng 1 record 8 B →
  kiểm ACK `0x51` + echo + length 0 + XOR/AA → đọc lại block → binary diff chỉ
  đúng byte dự kiến → đo âm thanh → rollback (ghi lại record gốc) → verify diff
  zero. EEPROM flush bất đồng bộ: readback RAM không chứng minh đã persist.
- Measurement phải ghi rõ thiết bị đo, mức input/output, tải, khoảng cách/mic,
  sample rate; không suy diễn kết quả khi thiếu phép đo.

---

## Test 1 — Routing Left only / Right only / không route (H8, r33 block 7)

1. **Hypothesis.** 8 byte r33 là trọng số lane cho output; `0x64` = 100%, `0x00` = 0%.
   Giả thuyết (chưa chứng minh): lane chẵn `0,2,4,6` = Left; lane lẻ `1,3,5,7` = Right.
2. **Baseline.** r33 record 33, offset block `0x108` (264), record hex
   `6464646464646464` (SHA-256 `b32914cd...a65830`); block 7 SHA-256
   `f30966f5...13e4`; bank SHA-256 `7f615bd0...1a0e`.
3. **Expected result.** `left` = chỉ âm thanh phía trái (nếu parity hypothesis đúng);
   `right` = chỉ phía phải; `none` = im lặng cả hai. Các byte ngoài r33 block 7
   không đổi. Nếu kết quả khác → parity hypothesis sai hoặc DSP diễn giải khác.
4. **Exact byte diff** (record 33, block offset `0x108..0x10F`):
   - `left_only`: `64 64 64 64 64 64 64 64` → `64 00 64 00 64 00 64 00`
     (`6400640064006400`); đổi record offset `1,3,5,7`: `0x64→0x00` (4 byte).
   - `right_only`: `64 64 64 64 64 64 64 64` → `00 64 00 64 00 64 00 64`
     (`0064006400640064`); đổi record offset `0,2,4,6`: `0x64→0x00` (4 byte).
   - `none`: `64 64 64 64 64 64 64 64` → `00 00 00 00 00 00 00 00`
     (`0000000000000000`); đổi record offset `0..7` (8 byte).
5. **Verification procedure.** Backup + SHA; ghi r33 block 7 qua Safety Layer
   (`experimental=True`, `risk_acknowledged=True`, giá trị thuộc allowlist
   `{0x00,0x64}`); kiểm ACK/echo; đọc lại block 7; diff chỉ 4 hoặc 8 byte tại
   `0x108..0x10F`; giữa các biến thể restore baseline `64×8`. Ghi chú:
   `Client.write_r33` cũ chỉ cho `0x00/0x64`; SDK chỉ mở `0x32` qua Experimental
   path có kiểm soát (Test 2).
6. **Measurement method.** Mic/loopback tách kênh L/R; tín hiệu test cố định;
   so RMS/peak từng phía với baseline all-100%. Nếu chỉ có 1 phía phát, ghi rõ
   phía nào và mức.
7. **Rollback.** Ghi lại r33 gốc `6464646464646464` từ backup; verify ACK,
   readback, diff zero.
8. **Stop condition.** Dừng ngay nếu mất tiếng kênh khác, tiếng lạ, trạng thái
   lạ, ACK/echo/checksum sai, readback mismatch, timeout hoặc disconnect; không
   retry tự động; rollback. Nếu mất cả hai phía/tiếng lạ ngoài dự kiến, dừng.

---

## Test 2 — Mixing weight 100 vs 50 (một lane r33, block 7)

1. **Hypothesis.** Byte lane r33 là trọng số % (hoặc hệ số trộn tương ứng):
   `0x64`=100%, `0x32`=50%. Nếu trộn biên độ tuyến tính, 50% cho ~−6.0 dB tại lane đó.
2. **Baseline.** r33 `6464646464646464` (record 33, block offset `0x108`, SHA-256
   `b32914cd...a65830`); block/bank SHA như Baseline chung.
3. **Expected result.** Lane 0 (Left hypothesis) giảm khoảng 6 dB so baseline nếu
   tuyến tính; các lane khác không đổi. Đây là dự đoán hypothesis, không phải hằng
   số đã xác minh.
4. **Exact byte diff** (record 33, lane 0):
   `64 64 64 64 64 64 64 64` → `32 64 64 64 64 64 64 64`
   (`3264646464646464`); record offset `0`: `0x64→0x32` (1 byte); block offset
   `0x108` (264): `0x64→0x32`.
5. **Verification procedure.** Backup; ghi r33 block 7 = `3264646464646464` qua
   Safety Layer với `experimental=True`, `risk_acknowledged=True` và
   `allow_experimental_values=True` (vì `0x32` bị allowlist cũ `{0,0x64}` chặn).
   Kiểm ACK/echo; đọc lại; diff đúng byte `0x108`; đo; rollback.
6. **Measurement method.** Đo RMS/peak kênh liên quan với tín hiệu test cố định;
   so baseline cùng điều kiện; ghi rõ nếu không quan sát được thay đổi hoặc
   nếu thay đổi không tuyến tính.
7. **Rollback.** Ghi lại `6464646464646464` từ backup; verify ACK/readback/diff zero.
8. **Stop condition.** Dừng nếu `0x32` bị từ chối ngoài dự kiến, có tiếng lạ,
   mất kênh, ACK/readback mismatch, timeout → không retry, rollback.

---

## Test 3 — Output gain raw 600, 570, 540, 480 (r31[2:4], block 7)

1. **Hypothesis.** r31 bytes 2..3 (`u16 LE`) là level/gain; DCP formatter hypothesis
   `display_dB = raw*0.1 − 60.0`: 600→0.0 dB, 570→−3.0 dB, 540→−6.0 dB,
   480→−12.0 dB. Chưa live-verify cho ZAC/DSP.
2. **Baseline.** r31 record 31, block offset `0xF8` (248), `0100580200000006`
   (SHA-256 `40d5c03f...01b0`); level raw 600 = `58 02` (0 dB candidate).
3. **Expected result.** Mức output H8 giảm tương ứng 0/−3/−6/−12 dB nếu hypothesis
   đúng; byte khác của r31 (`0,1,4..7`) giữ nguyên.
4. **Exact byte diff** (record 31, block offset `0xF8..0xFF`):
   - raw 570 (`3a 02`): `01 00 58 02 00 00 00 06` → `01 00 3a 02 00 00 00 06`
     (`01003a0200000006`); record offset 2: `0x58→0x3a` (1 byte; offset 3 giữ `02`).
   - raw 540 (`1c 02`): `01 00 58 02 00 00 00 06` → `01 00 1c 02 00 00 00 06`
     (`01001c0200000006`); record offset 2: `0x58→0x1c` (1 byte).
   - raw 480 (`e0 01`): `01 00 58 02 00 00 00 06` → `01 00 e0 01 00 00 00 06`
     (`0100e00100000006`); record offset 2 `0x58→0xe0`, offset 3 `0x02→0x01` (2 byte).
   - Baseline 600 (`58 02`) = 0 dB candidate, không ghi.
5. **Verification procedure.** Backup; lần lượt ghi level 570/540/480; giữa các
   lần restore `600`; mỗi lần kiểm ACK/echo, readback, diff đúng 1–2 byte tại
   `0xFA..0xFB` (block offset 250..251); restore baseline.
6. **Measurement method.** Đo mức output bằng loopback/điện áp hoặc SPL tại vị trí
   cố định; so dB tương đối với baseline 600; ghi rõ tín hiệu test và tải.
7. **Rollback.** Ghi lại r31 gốc `0100580200000006` (level 600) từ backup;
   verify ACK/readback/diff zero.
8. **Stop condition.** Dừng nếu output tăng thay vì giảm, mất kênh khác, tiếng lạ,
   clipping/bảo vệ, ACK/readback mismatch, timeout; không retry; rollback.

---

## Test 4 — PEQ 1000 Hz gain 0 dB và −12 dB (band 18, cần setup retune)

1. **Hypothesis.** r00..r30 là band EQ: `[u16 freq Hz][u16 gain raw][u16 Q raw][u8 pad][u8 pad]`;
   gain candidate `raw*0.1−60 dB`. **H8 mode 04 không có band đúng 1000 Hz**
   (band 18 = 1250 Hz, band 17 = 775 Hz, band 16 = 800 Hz). Chọn band 18,
   retune về 1000 Hz trước (biến setup có chủ ý), rồi so gain 600 (0 dB) với
   480 (−12 dB).
2. **Baseline.** band 18 = r18, block offset `0x90` (144), record
   `e204580200000000` (freq 1250=`e2 04`, gain 600=`58 02`, Q 0, pad 0;
   SHA-256 `b4abbd63...e8349b`). Block/bank SHA như Baseline chung.
3. **Expected result.** Sau retune, đáp tuyến tại 1000 Hz tương ứng band 18; gain
   480 tạo suy giảm ~−12 dB tại tâm so mức 0 dB. Không được bỏ qua bước setup;
   không được bịa baseline 1000 Hz từ dữ liệu H8.
4. **Exact byte diff** (band 18, block offset `0x90..0x97`, tuần tự):
   - Step 1 retune freq 1250→1000: `e2 04 58 02 00 00 00 00` →
     `e8 03 58 02 00 00 00 00` (`e803580200000000`); record offset 0 `0xe2→0xe8`,
     offset 1 `0x04→0x03` (2 byte).
   - Step 2 gain 600→480 (trên record đã retune): `e8 03 58 02 00 00 00 00` →
     `e8 03 e0 01 00 00 00 00` (`e803e00100000000`); record offset 2 `0x58→0xe0`,
     offset 3 `0x02→0x01` (2 byte).
   - Thứ tự bắt buộc: retune trước, đo lại baseline 1000 Hz, rồi đổi gain.
5. **Verification procedure.** Backup; xác nhận band 18 gốc; ghi freq=1000
   (`e803`); kiểm ACK/readback/diff đúng 2 byte tại `0x90..0x91`; đo đáp tuyến
   baseline mới tại 1000 Hz; ghi gain=480 (`e001`); kiểm readback/diff 2 byte tại
   `0x92..0x93`; đo lại; rollback gain về 600 rồi freq về 1250 (hoặc restore
   record gốc từ backup).
6. **Measurement method.** Sweep log tần số quanh 1000 Hz (ví dụ 500 Hz–2 kHz),
   đo biên độ; xác định mức tại 1000 Hz và điểm −3 dB; ghi rõ Q hiện tại của band
   18 (Q raw = 0 trong baseline) và giới hạn thiết bị đo.
7. **Rollback.** Restore band 18 gốc `e204580200000000` từ backup; verify
   ACK/readback/diff zero (hoặc hai bước ngược).
8. **Stop condition.** Dừng nếu retune không quan sát được hoặc gây tiếng lạ,
   clipping/bảo vệ, mất kênh, ACK/readback mismatch, timeout → dừng trước khi đổi
   gain, rollback, không retry.

---

## Test 5 — Q factor raw 52 vs 112 (band 20, 2000 Hz)

1. **Hypothesis.** Q raw lớn hơn → bandwidth hẹp hơn quanh tần số tâm; raw Q scale
   chưa xác minh. Chọn band 20 (2000 Hz, gain 600, Q baseline = 112 = `70 00`) để
   so trực tiếp 52 (`34 00`) vs 112 (`70 00`), giữ freq/gain.
2. **Baseline.** band 20 = r20, block offset `0xA0` (160), record
   `d007580270000000` (freq 2000=`d0 07`, gain 600=`58 02`, Q 112=`70 00`;
   SHA-256 `221f5a5e...aab9329`). Block/bank SHA như Baseline chung.
3. **Expected result.** Q=52 cho băng thông rộng hơn (đỉnh/notch rộng hơn) so
   Q=112 nếu raw Q tăng nghĩa là hẹp hơn; tần số tâm 2000 Hz và gain 600 giữ nguyên.
4. **Exact byte diff** (band 20, block offset `0xA0..0xA7`, tuần tự):
   - Step 1 Q 112→52: `d0 07 58 02 70 00 00 00` → `d0 07 58 02 34 00 00 00`
     (`d007580234000000`); record offset 4 `0x70→0x34`, offset 5 `0x00` giữ nguyên.
   - Step 2 Q 52→112 (trở về baseline): `d0 07 58 02 34 00 00 00` →
     `d0 07 58 02 70 00 00 00` (`d007580270000000`); record offset 4 `0x34→0x70`.
5. **Verification procedure.** Backup; xác nhận band 20 gốc (`d007580270000000`);
   ghi Q=52; kiểm ACK/readback/diff đúng byte 0xA4; sweep; ghi Q=112; kiểm
   readback/diff; sweep lại; verify baseline.
6. **Measurement method.** Sweep log quanh 2000 Hz (ví dụ 1–4 kHz); đo băng thông
   −3 dB hoặc hình dạng đỉnh; giữ input/gain/freq cố định.
7. **Rollback.** Restore band 20 `d007580270000000` từ backup; verify
   ACK/readback/diff zero.
8. **Stop condition.** Dừng nếu thay đổi Q gây mất ổn định/tiếng lạ/clipping/mất
   kênh, ACK/readback mismatch, timeout; không retry; rollback.

---

## Test 6 — HPF/LPF frequency, giữ type/slope (r32, block 7)

1. **Hypothesis.** r32 = `[u16 HPF Hz][u8 type][u8 slope][u16 LPF Hz][u8 type][u8 slope]`.
   Baseline H8 `3c 00 00 01 80 3e 00 01` = HPF 60 Hz / type 0 / slope 1 +
   LPF 16000 Hz / type 0 / slope 1. Đổi một tần số mỗi lần, giữ nguyên type/slope.
   Theo nhãn DCP680 static (Task-5; chưa chứng minh cho ZAC): type `0=Link_Ril`
   (Linkwitz-Riley), `1=Bessel`, `2=Butter_W` (Butterworth); HPF slope
   `0=6dB/Oct`, `1=12dB/Oct`; LPF slope phụ thuộc mode field `obj+0x840` (mode0
   `0..6=12..48 dB/Oct`, `7=OFF`; mode1 `0/1=12/24 dB/Oct`) nhưng mode **không
   có trong record 8 byte** ⇒ không gán được nhãn LPF slope cho ZAC.
2. **Baseline.** r32 record 32, block offset `0x100` (256), `3c000001803e0001`
   (SHA-256 `a197990a...32de`). Block/bank SHA như Baseline chung.
3. **Expected result.** HPF 120 Hz làm suy giảm bắt đầu cao hơn 60 Hz; LPF 8000 Hz
   làm suy giảm bắt đầu thấp hơn 16000 Hz; bytes type/slope (`2,3,5,6`) giữ
   nguyên. Lưu ý DCP clamp HPF≥1000 Hz không được chứng minh cho ZAC; baseline
   H8 HPF=60 Hz là dữ liệu thật nên không áp clamp DCP. Nếu schema DCP đúng cho
   ZAC: baseline type=Link_Ril, HPF slope=12dB/Oct; LPF slope không gán nhãn
   dB/oct (thiếu mode). DCP sanitize chỉ clamp HPF slope 7→6, không clamp
   LPF slope 7 (OFF hợp lệ), không clamp type.
4. **Exact byte diff** (record 32, block offset `0x100..0x107`):
   - HPF 60→120: `3c 00 00 01 80 3e 00 01` → `78 00 00 01 80 3e 00 01`
     (`78000001803e0001`); record offset 0 `0x3c→0x78` (1 byte; offset 1 vẫn `00`).
   - LPF 16000→8000: `3c 00 00 01 80 3e 00 01` → `3c 00 00 01 40 1f 00 01`
     (`3c000001401f0001`); record offset 4 `0x80→0x40`, offset 5 `0x3e→0x1f`
     (2 byte). (16000 = `0x3E80`, 8000 = `0x1F40`.)
5. **Verification procedure.** Backup; xác nhận r32 gốc; ghi HPF=120 (`7800`);
   kiểm ACK/readback/diff byte `0x100`; đo; restore HPF=60; ghi LPF=8000
   (`401f`); kiểm readback/diff byte `0x104..0x105`; đo; restore baseline.
6. **Measurement method.** Sweep log 10 Hz–20 kHz; xác định tần số cắt −3 dB
   (hoặc suy giảm tương đối) và độ dốc; ghi rõ giới hạn loa/amp/measurement chain.
7. **Rollback.** Restore r32 `3c000001803e0001` từ backup; verify
   ACK/readback/diff zero.
8. **Stop condition.** Dừng nếu mất dải tần ngoài dự kiến, tiếng lạ, clipping/bảo
   vệ, ACK/readback mismatch, timeout; không retry; rollback.

---

## Test 7 — Time alignment r31[4:6] raw 0, 10, 20 (block 7)

1. **Hypothesis.** r31 bytes 4..5 (`u16 LE`) là delay; hypothesis DCP:
   `raw < 100 → raw*0.1 ms`; `raw >= 100 → raw−90.0 ms`. Do đó raw 0/10/20 dự
   đoán 0.0/1.0/2.0 ms. Biên giới: raw 99→9.9 ms, raw 100→10.0 ms. Chưa live-verify
   cho ZAC/DSP.
2. **Baseline.** r31 record 31, block offset `0xF8` (248), `0100580200000006`
   (time raw `00 00`; SHA-256 `40d5c03f...01b0`). Block/bank SHA như Baseline chung.
3. **Expected result.** raw 10 trễ 1.0 ms, raw 20 trễ 2.0 ms nếu hypothesis đúng;
   ở 48 kHz tương ứng 48 và 96 mẫu (số nguyên mẫu chỉ là dự đoán hypothesis).
   Không khẳng định delay vật lý thực khi chưa đo.
4. **Exact byte diff** (record 31, block offset `0xF8..0xFF`):
   - raw 10: `01 00 58 02 00 00 00 06` → `01 00 58 02 0a 00 00 06`
     (`010058020a000006`); record offset 4 `0x00→0x0a` (offset 5 giữ `00`).
   - raw 20: `01 00 58 02 00 00 00 06` → `01 00 58 02 14 00 00 06`
     (`0100580214000006`); record offset 4 `0x00→0x14` (offset 5 giữ `00`).
   - Block offsets tương ứng `0xFC` (252) và byte đó.
5. **Verification procedure.** Backup; xác nhận time raw 0; ghi raw 10; kiểm
   ACK/readback/diff byte `0xFC`; đo impulse/MLS; restore raw 0; ghi raw 20; kiểm
   readback/diff; đo; restore baseline. Kiểm tra cả sample 48 kHz.
6. **Measurement method.** Impulse hoặc MLS; cross-correlation với baseline để đo
   độ trễ mẫu; 48 kHz → 1 ms = 48 samples; ghi rõ sample rate, độ phân giải và
   giới hạn đo.
7. **Rollback.** Restore r31 `0100580200000006` từ backup; verify
   ACK/readback/diff zero.
8. **Stop condition.** Dừng nếu trễ gây lệch kênh nghiêm trọng, tiếng lạ, mất
   tiếng, ACK/readback mismatch, timeout; không retry; rollback.

---

## Test 8 — Polarity candidate r31[1] 0→1 (GATED, cần risk review)

> **Gating mặc định: `enabled=false`, `requires_risk_review=true`.** Không đưa vào
> bất kỳ dry-run tự động nào. Chỉ xem xét sau khi hoàn tất và ký nhận checklist
> rủi ro. **Correction so với brief ban đầu:** brief ghi polarity ở r31[6], nhưng
> Task-5 static trên DCP680 cho thấy **r31[1] (obj+0x1e60) mới là POL**; r31[6]
> (obj+0x1e6a) là **EQ on/off** (getter `0x4afbb0`, setter `0x4afaf0`, propagate
> 31 EQ band objects) — không phải polarity. ZAC vẫn chưa live-verify.

1. **Hypothesis.** r31 byte 1 (0/1) là POL candidate theo DCP680 static: getter
   `0x4b17a0`, setter `0x4afa80`, formatter `0x4b4620` (`0="Pol+"`, `1="Pol-"`),
   UI family `0xbfe+ch` handler `0x4c4e30`. 0→1 có thể đảo pha 180° nếu ZAC cùng
   semantics; đây vẫn chỉ là candidate.
2. **Baseline.** r31 record 31, block offset `0xF8` (248), `0100580200000006`
   (byte 1 = `00`, byte 6 = `00`, byte 7 = `06`; SHA-256 `40d5c03f...01b0`).
   Block/bank SHA như Baseline chung. Lưu ý DCP defaults khác: `01 00 58 02 00
   00 01 00` (byte6=1, byte7=0) ⇒ tail mismatch, chỉ schema-similar.
3. **Expected result.** Nếu ZAC cùng semantics: đảo dấu impulse (đảo pha 180°),
   biên độ/đáp tuyến giữ nguyên. Nếu khác: có thể im tiếng hoặc hành vi khác —
   phải dừng ngay và rollback. Chỉ byte 1 đổi; byte 6 (EQ on/off candidate)
   không được chạm.
4. **Exact byte diff** (record 31, block offset `0xF8..0xFF`, byte 1 = block offset
   `0xF9` = 249):
   `01 00 58 02 00 00 00 06` → `01 01 58 02 00 00 00 06` (`0101580200000006`);
   record offset 1 `0x00→0x01` (1 byte).
5. **Verification procedure.** Không chạy nếu chưa hoàn tất risk checklist.
   Backup đầy đủ; xác nhận `0100580200000006` (byte1=0, byte6=0); ghi byte 1 = `01`
   qua Safety Layer (`experimental=True`, `risk_acknowledged=True`); kiểm
   ACK/echo; đọc lại; diff đúng byte `0xF9`; đo impulse ở mức nhỏ; kiểm tra
   dấu/DC/clipping; rollback.
6. **Measurement method.** Impulse/step ở mức an toàn; so dấu waveform
   (cross-correlation âm) với baseline; kiểm tra DC offset, biên độ, clipping, và
   mọi kênh khác. Ghi rõ mức input/output và thiết bị đo.
7. **Rollback.** Restore r31 `0100580200000006` (byte 1 = `00`) từ backup; verify
   ACK/readback/diff zero.
8. **Stop condition.** Dừng ngay nếu có DC/offset/clipping/bảo vệ loa/tiếng lạ,
   im tiếng, hoặc bất kỳ thay đổi ngoài dự kiến; không retry; rollback. Nếu
   byte 1 hành xử khác polarity → ghi nhận hypothesis bị bác bỏ và không suy
   diễn tiếp. Không dùng byte 6 cho thí nghiệm polarity này (DCP static: byte 6
   là EQ on/off).

### Risk review checklist cho Test 8 (bắt buộc trước khi bật)

- [ ] Xác nhận r31[1] mới là POL candidate theo DCP static; r31[6] là EQ on/off
  (không dùng cho polarity); chấp nhận rủi ro hành vi khác trên ZAC.
- [ ] Có backup SHA-256 và phương án rollback đã diễn tập trên Mock.
- [ ] Dùng tín hiệu nhỏ, không tải công suất lớn; có người quan sát/nghe/đo.
- [ ] Chuẩn bị dừng khẩn cấp; không gửi lệnh khác trong lúc test.
- [ ] Ghi mức input/output, thiết bị đo, thời điểm, người thực hiện.
- [ ] Sau test, rollback và verify diff zero; ghi rõ mọi giới hạn chưa xác minh.

---

## Addendum Task-5 (DCP680 static follow-up integrated)

Nguồn: `dcp680-task5-report.md`; code: `python-zac009/zac009_sdk/`. Tất cả vẫn là
chuẩn bị/offline, **không có thực nghiệm live**. DCP semantics dưới đây là
verified-static trên DCP680; ZAC vẫn `unverified-peer`/`unverified-data`.

- **r31[4:6] time alignment:** DCP680 formatter `FUN_004b4830` verified-static:
  `raw<100 → raw*0.1 ms`; `raw>=100 → (raw-100)+10.0 ms` = `raw-90 ms`.
  Liên tục tại biên: `99→9.9 ms`, `100→10.0 ms`, `101→11.0 ms`, `420→330.0 ms`.
  UI step handler clamp raw `[0, 0x3c0]` = `[0, 960]` (max 960 → 870.0 ms);
  setter `0x4af9d0` không clamp; **không tìm thấy parser ms→raw**.
  SDK helper `clamp_ui_raw_candidate`/`UI_MAX_RAW=960` chỉ là candidate, không
  auto-apply.
- **r31 layout:** byte0 enable; byte1 polarity POL (`0=Pol+`, `1=Pol-`); byte6
  EQ on/off; byte7 EQ preset index candidate. ZAC mode04 `01 00 58 02 00 00 00 06`
  (byte6=0, byte7=6) khác DCP defaults `01 00 58 02 00 00 01 00` (byte6=1, byte7=0).
- **r32 enums/sanitize:** DCP labels type `0=Link_Ril/1=Bessel/2=Butter_W`; HPF
  slope `0=6/1=12 dB/Oct`; LPF slope mode-dependent, mode field `obj+0x840` không
  có trong record 8B nên nhãn LPF slope ZAC không xác định. DCP sanitize
  `FUN_0043f870`: `hpf_freq<1000→1000`; `lpf_freq < hpf_freq` (strict) → `20000`;
  chỉ HPF slope `7→6`; **không clamp type, không clamp LPF slope 7 (OFF), không
  clamp LPF khi bằng**. SDK có `dcp_sanitize_candidate()` (không auto-apply).
- **r34/r35 (dialog 108):** DCP labels (medium confidence names; scale unverified)
  r34 `[Threshold, Ratio, At.Time, Re.Time]` defaults `[300,56,100,1]`; r35
  `[Level, At.Time, Re.Time]` defaults `[420,56,100,0]`; Level `raw*0.1-30 dBu`
  (420→12.0 dBu), At.Time `56→50 ms`, Re.Time unresolved (`0x4b4bc0` prints
  `Atk*N`/blank). ZAC r34 mode04 H8 `[4,56,500,1,0]` và r35
  `[420,56,500,0,1]` khác defaults ⇒ **không map ZAC sang Threshold/Ratio/...**;
  giữ `unverified-data`.
- **Source / NoiseGate:** dialog 108 Source id 2063 handler `FUN_0043a420` no-op,
  không storage; NoiseGate 2059/2060 → `FUN_004d3d60` → InData `+0x1e7c` →
  288B bank block0 `+0x108` (`r33[0]`) chỉ phần tử 0; propagation chưa xác minh.
- **Test 8 reason:** polarity candidate phải là `r31[1]` (exact diff
  `01 00 58 02 00 00 00 06` → `01 01 58 02 00 00 00 06`); r31[6] là EQ on/off,
  không dùng. Test 8 vẫn `enabled=false`, `requires_risk_review=true`.

---

## Ghi chú vận hành & giới hạn

- Tất cả 8 test ở trạng thái **chưa thực hiện**; `experiments.py::validate_plan`
  kiểm tra 8 mục bắt buộc, thứ tự, baseline SHA, byte diff, và gating Test 8.
- Dry-run trong `tests/test_experiments.py` chạy trên `MockDsp` với
  `SafetyLayer(experimental=True, risk_acknowledged=True,
  allow_experimental_values=True)` và ghi nhãn `SIMULATION`; chỉ chứng minh
  đường code/SDK hoạt động, **không phải** kết quả DSP.
- Đơn vị ý nghĩa (dB, %, ms, Hz) là hypothesis từ DCP680/static; ZAC semantics
  vẫn `unverified-peer`/`unverified-data`. Không nâng confidence từ mock.
- EEPROM flush bất đồng bộ: mọi test chỉ xác minh RAM readback; rollback phải
  chờ/verify persist theo quy trình riêng (không live test ở Phase 2).
