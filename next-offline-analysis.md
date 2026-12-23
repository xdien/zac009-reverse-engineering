# ZAC-009 — Điều tra offline tiếp theo (mục lục + kết luận)

Chỉ phân tích tĩnh/offline từ `input/flash_64k.bin` (`97a5085c…b2386`),
`verified-run/evidence/listing.tsv` (`1deaab52…6819`), decompiled, dữ liệu export/preset
và `/home/xdien/zac-chs-re-ghidra/` (DCP680). Không gửi lệnh USB/UART, không ghi
EEPROM/flash, không khai thác bug, không mạng.

## Bản đồ 8 mục ↔ tài liệu

| # | Mục | Tài liệu | Kết luận chính |
|---:|---|---|---|
| 1 | Command map USART1 | `usart1-command-map.md` | 36 sub A1 (TBB `0800B1CC`) + A2 (TBB `0800AE0A`), reply/echo/xor đầy đủ; 2 bug biên `block = sub−0x0B`; không sub delay/phase |
| 2 | G0/G1/G2 | `globals-g0-g1-g2.md` | G0/G1/G2 = 24B tại `0x200019D8` / EEPROM `0x390`; 50B blob là `0x200019A6`/`0x355` (không phải G2); capture I²C mâu thuẫn (15B) |
| 3 | Startup/clock/baud/GPIO/reset/handshake | `startup-clock-dsp.md` | boot→app; 72 MHz HSE×9 PCLK1 36/PCLK2 72; USART1/2 57600 BRR 0x04E2, USART3 0x0271; GPIO map; handshake gửi lặp group4 blk0 rec31 chờ `7F 7F 7F … 5A` |
| 4 | r34/r35 giả thuyết | `r34-r35-hypotheses.md` | MCU opaque, không hằng 48k/343; delay khả dĩ (ủng hộ yếu từ DCP); phase/compressor/limiter chưa chứng minh |
| 5 | `block == G0[0]` Bank03 | `bank03-condition-g0.md` | 2 chỗ (`080081A8`, `0800A2D4`) → `080098EC(3,..)` no-op vì serializer return group 3; dead code/handler dùng chung |
| 6 | So sánh DSP (DCP680) | `dsp-schema-compare.md` | cùng khuôn 288B/296B, EQ 8B + r32 HPF/LPF giống hệt; DCP có Delay/POL/Threshold/Attack/Release; group 3/4 cùng quy ước |
| 7 | Decoder USART2 | `usart2-decoder/` (`README.md`, `u2dec.py`, `test_u2dec.py`, sample) | decode `.sr`/raw/CSV, UART 8N1 57600, frame 5A/7F/55, XOR, self-test PASS |
| 8 | Parameter map GUI | `parameter-map.md`, `parameter-map.json` | bảng field id/offset/kiểu/mặc định/đường đọc-ghi/mức tin cậy cho global, Bank04, Bank03, panel |

## Kết luận xuyên suốt (rút gọn)

* **Verified (static)**: cấu trúc frame & lệnh panel, layout G0/G1/G2, EEPROM `0x390`,
  clock 72 MHz + baud 57600, GPIO chính, handshake gửi lặp r31 H1, Bank03 group3 bị vô
  hiệu, container record 288/296B giống CHS DCP680.
* **Unverified (data-based)**: ngữ nghĩa `G1.level`, `r31.level` (đơn vị), `r33`, `r34`,
  `r35`, `G2`, `r36`; `r34/r35` delay (chỉ ủng hộ yếu).
* **Unverified (peer)**: payload DSP 17B (trừ marker/status), ACK/timing, ý nghĩa vật lý
  các level, `G0[3]`/`G1[2,5]`/`G2`.
* **Bug tĩnh (chỉ ghi nhận, không gửi)**: A1 sub `0x13..0x22` `block = sub−0x0B` không
  kiểm `<10` → block 10..23; A1 group3 cho `block ≤ 5` trong khi Bank03 có 5 block.
* **I²C capture**: chỉ thấy 1 read 15B tại `0x390` (không khớp 24B) + 1B `0x3B0=0xFF`;
  không dùng làm bằng chứng layout; cần dump EEPROM hoặc capture đủ 24B.

## Script (prefix theo yêu cầu)

* `u1_handler_dump.py`, `u1_dump2.py`, `u1_a1_handler.txt`, `u1_a2_handler.txt`
* `glob_scan.py`, `glob_scan2.py`, `glob_i2c*.py`, `globals-g0-g1-g2.md`
* `start_vectors.py`
* `r3435_scan.py` (`r3435_scan.out`)
* `b3cond_scan.py` (`b3cond_scan.out`)
* `schemacmp_refs.py`, `paramap_dump.py` (`paramap_dump.out`), `paramap_b3dump.py`,
  `paramap_check.py`
* `u2dec.py`, `u2dec_mkraw.py`, `u2dec_selftest.raw/.sr`, `usart2-decoder/*`

## Cần gì để nâng mức tin cậy

1. Capture USART2 thật (PA2/PA3) — dùng `usart2-decoder/README.md`;
2. Capture USART1 panel (nếu có) — dùng `u2dec.py --sr … --baud 57600 --chans 0:TX,1:RX`;
3. EEPROM dump `0x390..0x3A7` + `0x9A0+` (qua USB A2 đọc, không phải ghi);
4. Phía DSP: firmware/tài liệu hoặc tìm hàm parse record trong DCP680 (trái với các hàm
   ghi `0x4D5xxx` đã đọc).
