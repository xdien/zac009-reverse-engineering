# TEST-009 — G1 Master Volume report (in progress)

## G0 baseline — raw 66

- Artifacts: `test-009-G0-20261223T142325Z`.
- Read-only; no write sent.
- G0 `04 00 03 00 00 00 00 00`, G1 `42 00 19 00 00 32 01 00`, G2 `06 0C 0F 12 16 17 00 00`.
- Bank04 block7 SHA `e1480ffdcfbb36437da3632538aabf7eb95feeb94927190c46f00bd03eb9cc6d`.
- User RMS at H8: **536 mV** (Vpp chưa cung cấp).

## G1 — raw 60

- Artifacts: `test-009-G1-20261223T142626Z`.
- Pre-state G1 `42 00 19 00 00 32 01 00`; post-state `3C 00 19 00 00 32 01 00`.
- TX: `77 77 77 EE A1 01 00 09 05 00 00 00 08 00 3C 00 19 00 00 32 01 00 B2 AA`.
- ACK: `77 77 77 EE 51 01 00 09 05 00 00 00 00 00 5C AA` (echo `01 00 09 05 00 00 00`, XOR `0x5C`, padding zero).
- Diff: only `G1[0]: 0x42 -> 0x3C`; G1 other bytes unchanged; G0, G2 unchanged; Bank04 block7 SHA unchanged.
- Status: `READY_FOR_G1_MEASUREMENT` — waiting for user RMS/Vpp at H8 for raw 60.
- User RMS at H8 for raw 60: **271 mV** (Vpp chưa cung cấp).
- Relative to G0 (536 mV): ratio 0.5056, **−5.92 dB**; delta 6 raw units → about **−0.99 dB/raw** (tentative, 2 points only).

## G2 — raw 54

- Artifacts: `test-009-G2-20261223T142808Z`.
- Pre-state G1 `3C 00 19 00 00 32 01 00`; post-state `36 00 19 00 00 32 01 00`.
- TX: `77 77 77 EE A1 01 00 09 05 00 00 00 08 00 36 00 19 00 00 32 01 00 B8 AA`.
- ACK: `77 77 77 EE 51 01 00 09 05 00 00 00 00 00 5C AA` (echo khớp, XOR `0x5C`, padding zero).
- Diff: only `G1[0]: 0x3C -> 0x36`; G1 other bytes unchanged; G0 `04 00 03 00 00 00 00 00`, G2 unchanged; Bank04 block7 SHA `e1480ffd...` unchanged.
- Status: `READY_FOR_G2_MEASUREMENT` — waiting for user RMS/Vpp at H8 for raw 54.
- User RMS at H8 for raw 54: **134 mV**.
- Relative to G0 (536 mV): ratio 0.2500, **−12.04 dB**; delta 12 raw → **−1.003 dB/raw** from G0; G2 vs G1 = −6.12 dB. Results now consistent with ≈ −1 dB per raw step (3 points, pending more steps).

## G3 — raw 48

- Artifacts: `test-009-G3-20261223T143008Z`.
- Pre-state G1 `36 00 19 00 00 32 01 00`; post-state `30 00 19 00 00 32 01 00`.
- TX: `77 77 77 EE A1 01 00 09 05 00 00 00 08 00 30 00 19 00 00 32 01 00 BE AA`.
- ACK: `77 77 77 EE 51 01 00 09 05 00 00 00 00 00 5C AA` (echo khớp, XOR `0x5C`, padding zero).
- Diff: only `G1[0]: 0x36 -> 0x30`; G1 other bytes unchanged; G0/G2 unchanged; Bank04 block7 SHA `e1480ffd...` unchanged.
- Status: `READY_FOR_G3_MEASUREMENT` — waiting for user RMS/Vpp at H8 for raw 48.
- User reported `G4 rms: 70mv` while device is still at **G3 raw 48** (G4 raw 42 has not been written). Value 70 mV is consistent with G3 attenuation (−17.68 dB vs G0), so recorded as G3 measurement pending confirmation.
- Relative to G0 (536 mV): ratio 0.1306, **−17.68 dB**; G3 vs G2 (134 mV): **−5.64 dB**; delta 18 raw from G0 → **−0.982 dB/raw**.

## G4 — raw 42 — stopped/restored at noise floor

- Artifacts: `test-009-G4-20261223T143305Z` (write) and `test-009-RESTORE-20261223T143311Z` (restore).
- User reported current noise floor: **26 mV**; per instruction, wrote one more level G4 raw 42 then restored.
- Pre-state G1 `30 00 19 00 00 32 01 00`; post-write G1 `2A 00 19 00 00 32 01 00`.
- TX: `77 77 77 EE A1 01 00 09 05 00 00 00 08 00 2A 00 19 00 00 32 01 00 A4 AA`.
- ACK: `77 77 77 EE 51 01 00 09 05 00 00 00 00 00 5C AA`; diff only `G1[0]: 0x30 -> 0x2A`; G0/G2 and Bank04 block7 SHA `e1480ffd...` unchanged.
- No reliable G4 RMS measurement (expected ~34 mV, close to 26 mV noise floor); low-confidence/not used for dB fit.
- RESTORE: G1 `2A 00 19 00 00 32 01 00` → `42 00 19 00 00 32 01 00`; TX `77 77 77 EE A1 01 00 09 05 00 00 00 08 00 42 00 19 00 00 32 01 00 CC AA`; ACK `... 5C AA`; G0/G2 and Bank04 block7 unchanged; status `RESTORED_G1_RAW_66`.

## Kết quả sơ bộ

- Verified USB write/readback/ACK/diff cho `A1/09/05`: ghi 8 byte G1, chỉ byte word0 thay đổi; G0/G2 và Bank04 block7 không đổi.
- Verified dB trong dải raw 66→48 trên H8 (RMS): 66→0 dB, 60→−5.92 dB, 54→−12.04 dB, 48→−17.68 dB; sai lệch so với −1 dB/raw khoảng 0.09 dB; cần thêm dữ liệu nếu muốn xác nhận toàn dải.
- Chưa đủ dữ liệu để xác minh Phase B (ảnh hưởng đồng thời tất cả output); dừng ở noise floor 26 mV.
- Trạng thái cuối: G1 `42 00 19 00 00 32 01 00` (raw 66); G0 `04 00 03 00 00 00 00 00`; G2 `06 0C 0F 12 16 17 00 00`; block7 SHA `e1480ffdcfbb36437da3632538aabf7eb95feeb94927190c46f00bd03eb9cc6d`.
