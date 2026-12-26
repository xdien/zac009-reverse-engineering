# TEST-010 — Chuẩn bị điều tra Parametric EQ / EQ Bypass runtime

Trạng thái: **STOPPED_BEFORE_HARDWARE_WRITE**
Ngày chuẩn bị: 2026-12-26 (UTC)
Firmware bench: `MLPH-EV1.03`

## 1. Bench và ràng buộc

- CH1: H1 RCA reference.
- CH2: H3 RCA target.
- Optical Left only.
- Time Alignment = 0; Polarity = Normal.
- Speaker power outputs disconnected.
- Không gửi write nào trong giai đoạn chuẩn bị này; không brute-force/automatic candidate scan.

## 2. Backup mới (read-only)

Cả hai backup được đọc lại từ bench hôm nay và giữ nguyên local:

| Mục | File | Kích thước | SHA-256 |
|---|---|---|---:|---|
| H3 Bank04 block 2 | `/home/xdien/workspaces/zac009-eq-runtime-20261226/eq-prep-b02-20261226T133322Z/block-04-b02.bin` | 296 B | `b5bd743a1b51eeee37882720c7eadf09408260ee5f02069a5e6b008bb8a9165f` |
| H1 Bank04 block 0 | `/home/xdien/workspaces/zac009-eq-runtime-20261226/eq-prep-b00-20261226T133324Z/block-04-b00.bin` | 296 B | `df8fc0fdccdec5e3887fafd8f49664c718e9ca1be6747562296397a255df9afa` |

H3 block2 đọc được:

- r17 (`0x88..0x8F`): `07 03 51 02 70 00 00 00` → freq raw `775`, gain raw `593`, Q raw `112`, reserved `00 00`.
- r31 (`0xF8..0xFF`): `01 00 58 02 00 00 00 06`.
  - `r31[0]=01` output enable (đã runtime verified trước đó).
  - `r31[1]=00` polarity Normal (đã runtime verified trên H3).
  - `r31[2:4]=58 02`; `r31[4:6]=00 00`; `r31[6]=00`; `r31[7]=06`.

H1 block0 cũng có r17 giống hệt H3: `07 03 51 02 70 00 00 00`; r31 giống hệt: `01 00 58 02 00 00 00 06`.

## 3. Static/semantic findings (evidence-separated)

### 3.1 ZAC EQ record `r00..r30`

- **VERIFIED_STATIC**: record 8 byte tại `0x000 + r*8` trong Bank04 block; MCU chỉ copy/serialize raw 8 byte, không đọc/scale/clamp/validate từng field (xem `r00-r30-eq-analysis.md`).
- **VERIFIED_STATIC (data)**: 930 record quan sát có 8 byte dạng `3×u16 LE + u16 reserved`; trong toàn bộ mẫu, hai byte cuối (`+6/+7`) luôn `0x0000`.
- **HYPOTHESIS**: field layout `freq @+0`, `gain @+2`, `Q/bandwidth @+4`, reserved @+6. Gain `600 = 0 dB`, `0.1 dB/LSB`; Q scale chưa xác minh (có thể 0.1/LSB). Không giả định byte `+6/+7` là bypass flag khi chưa có runtime proof.

### 3.2 DCP680 `FUN_004afaf0` và 31 band

- **VERIFIED_STATIC (DCP680)**: `FUN_004afaf0(eq_on)` lưu trạng thái EQ on/off vào `[obj+0x1E6A]`, gọi `FUN_004b0150` để propagate, rồi lặp 31 band qua `FUN_0060cc52(i)` và gọi `FUN_0047a4c0(band_obj, eq_on)`.
- **VERIFIED_STATIC (DCP680)**: `FUN_0047a4c0` ghi DWORD `eq_on` vào `[band_obj+0x844]` rồi gọi `0x4042ff`; getter `0x47a520` đọc lại `[band_obj+0x844]`. Đây là propagation trạng thái enable/active tới 31 band controller UI, không ghi vào 31 record 8 byte.
- **VERIFIED_STATIC (DCP680)**: `FUN_004afbb0` là getter đọc `[obj+0x1E6A]`. DCP680 writer cho r31 lấy byte6 từ vùng field này; DCP mặc định constructor là `1`, nghĩa `1 = EQ On`, `0 = EQ Off` theo static semantics.
- **VERIFIED_STATIC (DCP, bank 31-band)**: packer `FUN_004bb4a0` lấy 8 byte từ band object; byte6/7 không phải hằng trong code mà đi qua getter `FUN_004795f0` (`band+0x824`) và `FUN_00479670` (`band+0x7f0`). Tuy vậy, chưa xác minh hai field đó có phải per-band bypass hay không, và ZAC luôn thấy 0.
- **VERIFIED_STATIC (DCP680, r31[7])**: `r31[7]` (`+0xFF`) gắn getter `FUN_004b17e0`, được diễn giải là EQ preset index (mặc định `0`) trong DCP; ZAC baseline là `06`.
- **UNKNOWN (ZAC)**: firmware ZAC không có fixed-offset consumer nào cho `r31[6]` hoặc `r31[7]`; chỉ pass-through raw record. Không chuyển kết luận DCP sang ZAC khi chưa test runtime.

### 3.3 GUI controls (DCP680 static)

- **VERIFIED_STATIC (DCP680 resources)**: dialog `136` có nút `ALLBYPASS` ID `1976` và 31 nút `BY` ID `5320..5350` (còn thêm hai control text `BY` ID `5686`, `5687`, ngữ nghĩa chưa rõ).
- **VERIFIED_STATIC (DCP680 resources)**: dialog `382` có 31 nút `BY` ID `3900..3930`, đi kèm các spin field theo band.
- **UNKNOWN**: không tìm thấy entry message-map/handler trực tiếp cho các control ID này trong dữ liệu đã scan; chưa nối được nút `BY`/`ALLBYPASS` với một byte/handler cụ thể. Vì vậy không thể tuyên bố một GUI control của DCP tương ứng với `r31[6]` hay per-band flag của record 8 byte.
- **UNKNOWN (ZAC)**: ZAC không có GUI; câu hỏi EQ bypass/enable có tồn tại trên ZAC hay không vẫn chưa được chứng minh.

## 4. Blocker/rủi ro cần biết trước khi viết

Baseline H3 có `r31[6]=00`. Static DCP lại cho `r31[6]=1` là EQ On/Off và default `1`.

- Nếu ZAC dùng cùng semantics (`1=On`, `0=Off/bypass`) thì H3 hiện đang **EQ Off**, và mọi write gain vào r00..r30 sẽ **không tạo thay đổi audio**.
- Do yêu cầu thứ tự "không chạy thí nghiệm r31[6] cho đến khi individual EQ được verify", một kết quả NEG6 không đổi **không đủ** để kết luận band hỏng hoặc gain encoding sai. Khi đó phải dừng, báo `r31[6]=0` blocker và xin phép user trước khi chạy thí nghiệm `r31[6]`.
- Không suy diễn rằng đã tìm ra bypass/enable nếu NEG6 không có hiệu ứng.

## 5. Candidate band 1 kHz trên H3

Không có band nào có freq raw đúng `1000 Hz`. Ba band gần nhất:

- r16: `800 Hz`, gain `600`, Q `0` (band flat).
- r17: `775 Hz`, gain `593`, Q `112` (đang active, gain/Q khác mặc định; slot template nominal 1 kHz).
- r18: `1250 Hz`, gain `600`, Q `0`.

**Candidate chính: r17**, test tại đúng center hiện tại **775 Hz**. Lý do: r17 là slot nominal 1 kHz trong template ISO, đang có gain/Q khác 0 nên thích hợp nhất để kiểm tra một band PEQ đơn lẻ; không đổi frequency cùng lúc để giữ single-variable write.

Nếu bắt buộc center đúng 1000 Hz, thí nghiệm phụ F1 (không nằm trong single-band gain write đầu tiên) đổi riêng frequency r17 `775→1000`:

- Target r17: `E8 03 51 02 70 00 00 00`.
- Frame: `77 77 77 EE A1 01 00 04 02 11 00 00 08 00 E8 03 51 02 70 00 00 00 77 AA`.
- Diff so baseline: `0x88: 0x07 → 0xE8` (byte `0x89=0x03` giữ nguyên).
- Block SHA dự kiến: `00d70037d2111876bb175aa1ebbfcb4ed0d067e088fb3dcdefc7ab5eda80e9bc`.
- Nếu chạy F1 rồi mới test gain thì các payload NEG6/POS6 phải dùng frequency 1000 (`E8 03...`), không dùng bảng baseline 775 bên dưới.

## 6. Exact write payloads (chưa gửi)

### 6.1 NEG6 — target band gain `-6.0 dB` (`raw 540`)

Target r17 (`0x88..0x8F`): `07 03 1C 02 70 00 00 00`.

- Frame: `77 77 77 EE A1 01 00 04 02 11 00 00 08 00 07 03 1C 02 70 00 00 00 D5 AA`.
- ACK mong đợi: `77 77 77 EE 51 01 00 04 02 11 00 00 00 00 47 AA` (echo `01 00 04 02 11 00 00`, XOR `0x47`).
- Predecessor: baseline SHA `b5bd743a...`.
- Dry-run diff: chỉ `0x8A: 0x51 → 0x1C` (gain raw `593 → 540`); Q/freq/flags giữ nguyên.
- Expected block SHA: `8fa97471f706c63363e0f32e9639eb17c2fd26b9ad262ca93c86a40ddeff997e`.
- Confirmation phrase: `CONFIRM EQ WRITE block=2 record=0x11 gain=540`.

### 6.2 POS6 — target band gain `+6.0 dB` (`raw 660`), chỉ khi đủ headroom

Target r17 (`0x88..0x8F`): `07 03 94 02 70 00 00 00`.

- Frame: `77 77 77 EE A1 01 00 04 02 11 00 00 08 00 07 03 94 02 70 00 00 00 5D AA`.
- ACK mong đợi: `77 77 77 EE 51 01 00 04 02 11 00 00 00 00 47 AA`.
- Predecessor đề xuất: baseline đã restore (`b5bd...`).
- Dry-run diff từ baseline: chỉ `0x8A: 0x51 → 0x94` (gain raw `593 → 660`). Nếu chạy trực tiếp từ NEG6 mà chưa restore: `0x8A: 0x1C → 0x94`; expected SHA vẫn `5bef...`.
- Expected block SHA: `5bef3431ed96214b2f5e86a5233489a619094d30ed166129c382839febb5360f`.
- Confirmation phrase: `CONFIRM EQ WRITE block=2 record=0x11 gain=660`.

### 6.3 RESTORE r17 về baseline

Target r17: `07 03 51 02 70 00 00 00`.

- Frame: `77 77 77 EE A1 01 00 04 02 11 00 00 08 00 07 03 51 02 70 00 00 00 98 AA`.
- ACK mong đợi: `77 77 77 EE 51 01 00 04 02 11 00 00 00 00 47 AA`.
- Dry-run diff từ NEG6: `0x8A: 0x1C → 0x51`; từ POS6: `0x8A: 0x94 → 0x51`.
- Expected block SHA: `b5bd743a1b51eeee37882720c7eadf09408260ee5f02069a5e6b008bb8a9165f` (baseline).
- Confirmation phrase: `CONFIRM EQ RESTORE block=2 record=0x11 r17=0703510270000000`.

### 6.4 Conditional `r31[6]` experiment — chỉ sau khi individual EQ verified

Chỉ chạy nếu NEG6/POS6 đã cho thay đổi đo được ở center và phân biệt được với global gain. Khi đó, từ baseline đã restore:

Target r31: `01 00 58 02 00 00 01 06` (chỉ `r31[6]: 0x00 → 0x01`).

- Frame: `77 77 77 EE A1 01 00 04 02 1F 00 00 08 00 01 00 58 02 00 00 01 06 ED AA`.
- ACK mong đợi: `77 77 77 EE 51 01 00 04 02 1F 00 00 00 00 49 AA` (echo `01 00 04 02 1F 00 00`, XOR `0x49`).
- Dry-run diff từ baseline: chỉ `0xFE: 0x00 → 0x01`; `0xFF=06` giữ nguyên.
- Expected block SHA: `9809dd3cb094e387e94ca1513085b2e1eb87979bd5e3557d1ad575a3ebb61084`.
- Confirmation phrase: `CONFIRM EQ BYPASS TEST block=2 record=0x1F r31=0100580200000106`.
- Observation cần phân loại: nếu EQ curve biến mất/flat hoặc đổi khác → `r31[6]` có liên quan enable/bypass (chỉ kết luận cho state này); nếu không đổi → chưa chứng minh 1 là bypass.
- Restore: target r31 `01 00 58 02 00 00 00 06`, frame `77 77 77 EE A1 01 00 04 02 1F 00 00 08 00 01 00 58 02 00 00 00 06 EC AA`; expected SHA `b5bd743a...`; confirmation `CONFIRM EQ BYPASS RESTORE block=2 record=0x1F r31=0100580200000006`.
- Nếu muốn test `r31[6]=1` khi NEG6 còn active (không khuyến nghị vì hai thay đổi cùng lúc): block SHA dự kiến `d7ee05aa6f48c11cea89b9820b1af497e6c90d41b3397e834ca96b9fb3fe6280`, diff từ baseline `0x8A:51→1C` và `0xFE:00→01`.

## 7. Measurement procedure (dự kiến)

1. Trước mọi write, đo baseline ổn định trên H3 tại:
   - center của candidate: **775 Hz**;
   - ngoài band: **300 Hz** và **2000 Hz** (khuyến nghị thêm sweep hẹp để thấy Q).
   - Khóa mức input Optical Left; dùng CH1/H1 làm reference chuẩn hóa nếu nguồn có drift.
2. Ghi cả waveform/peak và RMS tại mỗi tần số; kiểm tra không clipping trước khi chấp nhận số đo.
3. Dự đoán nếu gain scale `0.1 dB/LSB`:
   - NEG6: `raw 593 → 540` = `-5.3 dB` tại center so baseline; tại 300/2000 Hz gần như `0 dB` (khác biệt rõ với global gain).
   - POS6: `raw 593 → 660` = `+6.7 dB` tại center so baseline; ngoài band gần như `0 dB`.
   - Hai điểm này cho phép kiểm tra gain encoding và tính local của PEQ. Nếu mọi tần số đều giảm/tăng xấp xỉ nhau thì đó là global gain, không phải band PEQ.
4. Sau NEG6, verify readback SHA `8fa974...` đúng đầy đủ trước khi đo; sau đo restore baseline và verify SHA `b5bd...`.
5. Chỉ thực hiện POS6 nếu headroom đủ: không clipped/flat-top ở H1/H3, còn biên an toàn ≥ 8 dB so với mức cắt/ão; nếu không, bỏ POS6 và báo headroom insufficient.
6. Sau POS6 đo cùng tần số, restore baseline, verify SHA lần cuối; H1 block0 phải vẫn giữ `df8fc0...`.

## 8. Restore và stop rules

- Restore chuẩn: gửi frame RESTORE r17 ở §6.3; đọc lại block2 phải ra SHA baseline `b5bd743a1b51eeee37882720c7eadf09408260ee5f02069a5e6b008bb8a9165f`.
- Không power-cycle, không EEPROM command, không thay preset khác; EEPROM/persistence vẫn `UNVERIFIED` (`persisted_verified=false`).
- Nếu ACK không khớp, SHA readback khác dự kiến, hoặc có bất kỳ byte nào khác thay đổi: dừng ngay, không tự retry; khôi phục từ backup đã lưu sau khi báo user.
- Trạng thái hiện tại: **không có hardware write nào được thực hiện trong TEST-010 prep**.
