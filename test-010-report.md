# TEST-010 — Parametric EQ / EQ Bypass runtime report

## Trạng thái hiện tại

**RESTORED_VERIFIED** — operator đã hoàn tất sweep NEG6 + baseline restore; kết quả đo đã archive và classification cập nhật trong `test-010-runtime-evidence.md`. Bench hiện tại = baseline ban đầu (SHA `b5bd743a...`). Từ đây trở xuống là log thao tác, không phải kết luận đo.

## Backup trước ghi

- H3 block2: `b5bd743a1b51eeee37882720c7eadf09408260ee5f02069a5e6b008bb8a9165f`
- H1 block0: `df8fc0fdccdec5e3887fafd8f49664c718e9ca1be6747562296397a255df9afa`

## NEG6 — approved write

- Timestamp UTC: `2026-12-26T13:45:16Z` (backup post-write `2026-12-26T13:45:16.390Z`).
- Tool: `test-010-eq-write.py neg6 --backup runs/eq-prep-b02-20261226T133322Z --execute` (remote `phase2-readonly`).
- Phrase đã nhập chính xác: `CONFIRM EQ WRITE block=2 record=0x11 gain=540`.
- TX frame: `77 77 77 EE A1 01 00 04 02 11 00 00 08 00 07 03 1C 02 70 00 00 00 D5 AA`.
- ACK: type `81` (`0x51`), address `1`, slot `0`, group `4`, opcode `2`, block `2`, selector/record `17` (`0x11`), echo `0000`.
- Writes sent: `1`; write status `verified`.
- Readback r17: `07 03 1C 02 70 00 00 00` (`gain raw 540`).
- Readback block SHA-256: `8fa97471f706c63363e0f32e9639eb17c2fd26b9ad262ca93c86a40ddeff997e` (khớp dự kiến).
- Block diff duy nhất: `0x8A: 0x51 → 0x1C`; tất cả 295 byte còn lại không đổi.
- r31/H1: H1 SHA trước/sau `df8fc0...` không đổi; r31 H3 vẫn `01 00 58 02 00 00 00 06`.
- Post-write read-only backups:
  - `post-eq-neg6-b02-20261226T134516Z` (SHA `8fa974...`)
  - `post-eq-neg6-b00-20261226T134517Z` (SHA `df8fc0...`)
- `persisted_verified: false`; EEPROM/power-cycle chưa kiểm tra.

## Đo dự kiến

- Center band r17: `775 Hz`.
- Ngoài band: `300 Hz`, `2000 Hz` (khuyến nghị kèm sweep để kiểm tra Q/shape).
- Nếu `0.1 dB/LSB`: `raw 593 → 540` = **−5.3 dB tại 775 Hz** so baseline; gần `0 dB` tại 300/2000 Hz.
- Chưa có kết quả đo người dùng; chưa kết luận gain encoding hay band hoạt động.

## Restore đã thực hiện

- Thời điểm restore (UTC): `2026-12-26T13:52:17Z` (backup post-restore).
- Lý do: operator quên đo baseline Vpp trước khi chuyển trạng thái; yêu cầu quay về trạng thái trước đó.
- Phrase đã nhập chính xác: `CONFIRM EQ RESTORE block=2 record=0x11 r17=0703510270000000`.
- TX frame: `77 77 77 EE A1 01 00 04 02 11 00 00 08 00 07 03 51 02 70 00 00 00 98 AA`.
- ACK: type `81`, address `1`, slot `0`, group `4`, opcode `2`, block `2`, selector/record `17`, echo `0000`.
- r17: `07 03 1C 02 70 00 00 00` → `07 03 51 02 70 00 00 00`; diff duy nhất `0x8A: 0x1C → 0x51`.
- Readback block SHA-256: `b5bd743a1b51eeee37882720c7eadf09408260ee5f02069a5e6b008bb8a9165f` (khớp baseline).
- H1 block0 trước/sau restore: `df8fc0fdccdec5e3887fafd8f49664c718e9ca1be6747562296397a255df9afa` (không đổi).
- r31 H3 vẫn `01 00 58 02 00 00 00 06`; `writes_sent=1`, `readback_verified=true`.
- Post-restore read-only backups:
  - `post-eq-restore-b02-20261226T135217Z` (SHA `b5bd743a...`)
  - `post-eq-restore-b00-20261226T135218Z` (SHA `df8fc0fd...`)
- `persisted_verified: false`; chưa kiểm tra EEPROM/power-cycle.
- Ghi chú công cụ: lần gọi restore đầu tiên bị `REFUSED_BASELINE_MISMATCH` trước khi gửi write do script chưa chấp nhận trạng thái NEG6 là predecessor hợp lệ cho restore; đã sửa điều kiện predecessor, validate lại dry-run, rồi mới gửi đúng 1 restore write.

## NEG6 lần 2 (sau restore)

- Thời điểm post-write backup (UTC): `2026-12-26T13:58:25Z`.
- Operator yêu cầu chuyển lại NEG6 sau khi restore để đo baseline; exact phrase dùng: `CONFIRM EQ WRITE block=2 record=0x11 gain=540`.
- TX frame: `77 77 77 EE A1 01 00 04 02 11 00 00 08 00 07 03 1C 02 70 00 00 00 D5 AA`.
- ACK: type `81`, address `1`, slot `0`, group `4`, opcode `2`, block `2`, selector/record `17`, echo `0000`.
- r17 `07 03 51 02 70 00 00 00` → `07 03 1C 02 70 00 00 00`; diff duy nhất `0x8A: 0x51 → 0x1C`.
- Readback block SHA-256: `8fa97471f706c63363e0f32e9639eb17c2fd26b9ad262ca93c86a40ddeff997e`.
- H1 block0 trước/sau: `df8fc0fdccdec5e3887fafd8f49664c718e9ca1be6747562296397a255df9afa` (không đổi); r31 H3 vẫn `01 00 58 02 00 00 00 06`.
- Post-write backup: `post-eq-neg6-rerun-b02-20261226T135825Z`.
- `writes_sent=1`, `readback_verified=true`, `persisted_verified=false`.
- Chưa restore lại; chưa có số đo sau NEG6.

## Restore lần 2 (sau NEG6 rerun)

- Thời điểm post-restore backup (UTC): `2026-12-26T14:07:59Z`.
- Exact phrase đã nhập: `CONFIRM EQ RESTORE block=2 record=0x11 r17=0703510270000000`.
- TX frame: `77 77 77 EE A1 01 00 04 02 11 00 00 08 00 07 03 51 02 70 00 00 00 98 AA`.
- ACK: type `81`, address `1`, slot `0`, group `4`, opcode `2`, block `2`, selector/record `17`, echo `0000`.
- r17 `07 03 1C 02 70 00 00 00` → `07 03 51 02 70 00 00 00`; diff duy nhất `0x8A: 0x1C → 0x51`.
- Readback block SHA-256: `b5bd743a1b51eeee37882720c7eadf09408260ee5f02069a5e6b008bb8a9165f`.
- H1 block0 trước/sau: `df8fc0fdccdec5e3887fafd8f49664c718e9ca1be6747562296397a255df9afa` (không đổi); r31 H3 vẫn `01 00 58 02 00 00 00 06`.
- Post-restore backup: `post-eq-restore2-b02-20261226T140759Z`.
- `writes_sent=1`, `readback_verified=true`, `persisted_verified=false`.

## Operator measurement sweep (sau restore lần 2)

- Operator cung cấp bảng Vpp 11 tần số 500–1250 Hz cho NEG6 và restored, mỗi trạng thái có H1 reference + H3 target.
- Normalized center change tại 775 Hz: **−5.1068 dB** (predicted −5.3 dB theo gain raw 593→540 và 0.1 dB/raw).
- Toàn bộ raw table và normalized response: `test-010-measurements.csv`; chi tiết/evidence classification: `test-010-runtime-evidence.md`.
- Quan sát cũ 775 Hz NEG6 H3 = 230 mVpp khác lần đo sau 180 mVpp được giữ riêng như unpaired observation; không dùng để normalize.
- Q fit Q≈1.55 / RMS0.77 dB chỉ là curve-fit HYPOTHESIS; Q encoding ZAC vẫn UNKNOWN. Static DCP680 Q analysis: `q-encoding-static-analysis.md`.
- Chưa có TEST-011 hardware write; plan riêng ở `test-011-prep-report.md`.
