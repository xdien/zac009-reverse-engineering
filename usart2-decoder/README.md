# USART2 decoder (ZAC-009, offline)

`u2dec.py` — đọc capture logic-analyzer (`.sr` của sigrok, raw, hoặc CSV) và decode:

* UART 8N1 (mặc định **57600 baud** — đã xác minh tĩnh từ firmware: cfg baud `0xE100`
  = 57600; BRR do `08009DA0` tính: USART1 @PCLK2=72 MHz → `0x04E2`, USART2/3 @PCLK1=36 MHz
  → `0x0271`. **Sửa 2026-12-23**: bản trước ghi nhầm USART2 BRR `0x04E2` / APB2; nếu
  ghi `0x04E2` vào USART2 ở PCLK1=36 MHz thì baud mới là 28800. Xem
  `../baud-usart2-audit.md`, `../baud_calc.py --check`);
* Frame **USART2 MCU→DSP** (`5A 5A 5A EE 51 01 03 grp p2 p3 flag 08 d0..d7 p2 p3 xor AA`,
  24 byte; kiểm XOR);
* Frame **USART2 DSP→MCU** (`7F 7F 7F` + 17 byte, byte[16] phải `5A`; in `status=byte[15]`);
* Frame **USART1 panel** (`55 55 55 DD … A5`, A1/A2 request + response) — bonus.

Chỉ đọc file; không mở serial port, không gửi gì tới thiết bị.

## Dùng khi có capture

Cách 1 — `.sr` (khuyến nghị; dùng `sigrok-cli` hoặc PulseView lưu raw logic):

```bash
sigrok-cli -d <driver> --config samplerate=2m --channels 0,1 \
  --samples 10000000 -o usart2.sr
# ch0 = TX (MCU->DSP hoặc theo dây đo), ch1 = RX (DSP->MCU)
python3 u2dec.py --sr usart2.sr --baud 57600 --chans 0:TX,1:RX
```

Cách 2 — raw 1 byte/sample (bit0 = kênh 0, bit1 = kênh 1; đúng như `logic-1-1` của sigrok):

```bash
python3 u2dec.py --raw capture.bin --rate 2000000 --unitsize 1 --chans 0:TX,1:RX
```

Cách 3 — CSV `time,value` hoặc mỗi dòng một mẫu 0/1:

```bash
python3 u2dec.py --csv capture.csv --rate 2000000 --chans 0:TX,1:RX
```

Tùy chọn: `--invert` (đảo mức), `--msb-first`, `--parity even|odd`, `--stop 1`,
`--show-bytes` (in từng byte kèm timestamp), `--max-frames N`.
Capture 2 kênh: nếu không chắc chắn kênh nào là TX/RX, chạy riêng từng kênh rồi so
(MCU→DSP bắt đầu bằng `5A 5A 5A EE`; DSP→MCU bắt đầu `7F 7F 7F`; panel `55 55 55 DD`).

### Ghi chú về capture

* Đo **PA2** (USART2_TX từ MCU) và **PA3** (USART2_RX) — hoặc trực tiếp chân chân
  RX/TX của DSP. Idle = mức cao (3V3); nếu đầu đo đảo → `--invert`.
* Samplerate nên **≥ 10× baud**: 2 MHz trở lên cho 57600 (mặc định 1 MHz vẫn đủ:
  17.36 mẫu/bit, decoder đã test cả 1 MHz / 2 MHz).
* Decoder lấy mẫu giữa bit (start + 1.5 bit, ..., stop + 0.5 bit), chịu được lệch
  ±2–3 % tần số bit.

## Frame đã biết

```
MCU->DSP (24B):  5A 5A 5A EE 51 01 03 <grp> <p2> <p3> <flag> 08 <d0..d7> <p2> <p3> <xor> AA
                 grp=4: Bank04[block=p2][record=p3] 8 byte
                 grp=9: global[record=p3] (0=G0, 1=G1, 2=G2)
                 grp=1/2/3: firmware không gửi (serializer return ngay)
                 xor = XOR các byte index 4..21
DSP->MCU (20B):  7F 7F 7F <17 byte>   (byte16 phải = 5A; status = byte15)
USART1 panel:    55 55 55 DD <body> A5
                 request:  A1/A2 sub p1 p2 p3 xor
                 response: <len> 51|53 <a1|a2> ... xor A5
                 lỗi:      55 55 55 DD 04 52 56 A5
```
(Chi tiết ngữ nghĩa: `../usart1-command-map.md`, `../startup-clock-dsp.md` §7.)

## Cold-boot decoder (`boot_decode.py`)

`boot_decode.py` dùng `u2dec` để đọc capture `.sr` (ch0=TX, ch1=RX), phân loại
các phase của chuỗi khởi động, liệt kê frame group 9 và **khôi phục Bank04** từ
sweep bulk 360 record (block 0–9 × record 0–35):

```bash
python3 boot_decode.py --sr fixtures/coldboot-60s-20261231.sr \
    --json /tmp/boot-summary.json --bank04 /tmp/bank04.bin
```

* Phase tìm được: `handshake_retry` (group 4, block 0, rec 31, flag 0) →
  `mode_apply` → `bulk_prologue` → `bulk_sweep` (360) → `bulk_epilogue` →
  `mode_apply` → `steady_resend` (group 9 rec 1 mỗi ~36.75 ms).
* `--bank04` ghi 2880 byte (block-major, rec 0..35).
* Không mở serial port, không chạm thiết bị — chỉ đọc file.
* Fixture mẫu: `fixtures/coldboot-60s-20261231.sr` (60 s @ 2 MS/s, sha256
  `208496bd…8f33f`). Regression: `python-zac009/tests/test_boot_capture_regression.py`.
  Phân tích chi tiết + phân loại CONFIRMED/HYPOTHESIS/UNKNOWN: `../usart2-coldboot-analysis.md`.

## Tự kiểm (offline)

```bash
python3 u2dec.py --self-test
python3 test_u2dec.py
```

`test_u2dec.py` kiểm: synthesize bitstream UART 8N1 → decode → parse frame tx/rx/panel,
so khớp XOR, bắt checksum sai, thử các tổ hợp rate/baud (1 MHz/2 MHz × 57600/115200),
invert/MSB-first, nạp `.sr`, nạp raw. Output kỳ vọng: `ALL PASS`.

Ví dụ với file mẫu trong thư mục này:

```bash
python3 u2dec.py --sr sample-selftest.sr --baud 57600
```

Kỳ vọng in ra 1 frame `USART2_TX grp=0x04 Bank04[block=2][rec=31] … xor OK`, và 1 frame
`USART2_RX payload=… marker=0x5A OK`.

## Giới hạn

* Capture thật trong workspace: `fixtures/coldboot-60s-20261231.sr` (cold boot
  60 s, 1502 TX + 1254 RX frame, 0 dropout). Từ 2026-12-31 layout frame, XOR,
  thứ tự bulk và giá trị Bank04 đã đối chiếu bằng capture này
  (`../usart2-coldboot-analysis.md`); timing/DSP payload vẫn chỉ là quan sát
  một lần chạy. Trước đó chỉ có capture I²C.
* Decoder không giải mã payload DSP (17 byte) ngoài byte status/marker.
