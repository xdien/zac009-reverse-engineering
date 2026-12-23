# TEST-009 — Chuẩn bị và baseline G0

## Trạng thái

- Đã tạo spec `TEST-009_Master_Volume.txt` và script `test-009-g1-write.py`.
- Đã chạy `python3 test-009-g1-write.py G0` trên Gentoo — **read-only, không gửi write**.
- Artifacts local + Gentoo: `test-009-G0-20261223T142325Z`.

## Preflight G0 (raw 66 baseline)

- Firmware: `MLPH-EV1.03`.
- G0: `04 00 03 00 00 00 00 00`.
- G1: `42 00 19 00 00 32 01 00` (word0 raw 66; tail `19 00 00 32 01 00`).
- G2: `06 0C 0F 12 16 17 00 00`.
- Bank 04 block 7 SHA-256: `e1480ffdcfbb36437da3632538aabf7eb95feeb94927190c46f00bd03eb9cc6d`.
- r19 `40 06 58 02 70 00 00 00`; r31 `01 00 58 02 00 00 00 06`; r32 `3C 00 00 01 80 3E 00 01`; r33 `64 00 00 00 00 00 00 00`.
- Script status: `READY_FOR_G0_BASELINE_MEASUREMENT`.
- Không có byte nào bị thay đổi; block 7 before/after SHA giống nhau.

## Chuẩn bị sẵn sàng

- Các bước sẽ thực hiện: G1 raw 60 → G2 54 → G3 48 → G4 42 → G5 36 → G6 30 → G7 24 → G8 18 → G9 12 → G10 6 → G11 0; mỗi bước một A1/09/05, dừng chờ user đo RMS/Vpp.
- RESTORE (`python3 test-009-g1-write.py RESTORE`) đưa G1 về `42 00 19 00 00 32 01 00`.
- Chưa gửi bất kỳ lệnh ghi G1 nào; sẵn sàng người dùng đo baseline G0 và xác nhận chuyển G1.
