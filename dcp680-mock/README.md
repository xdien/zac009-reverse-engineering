# dcp680-mock — mock transport cục bộ (offline, không thiết bị)

Mục tiêu: quan sát frame CHS/ZAC mà **không gửi gì tới phần cứng thật**. Mock chạy
trên PTY (pseudo-terminal) của Linux — không phải cổng COM vật lý, không USB.

## Transport thực của DCP680 (đã xác định static)

- **COM serial**: `KERNEL32` `CreateFileA/SetupComm/SetCommState/SetCommTimeouts/
  WaitCommEvent/PurgeComm/ClearCommError/BuildCommDCBA`; string `\\.\`/`COM%d`.
- **USB HID**: `SETUPAPI` (`SetupDi*`) + `HID.DLL` (`HidD_GetHidGuid`, `HidD_GetAttributes`);
  registry `Software\DCP680.exe\USB`.
- Dialog 144/270 "Link" có control id **1888=COM**, **1799=WIFI**, **1798=USB**.
- Khung app dựng (`FUN_0043fc80`, buffer `0x81CE00`): `68 68 68 EE` + `A1`/`A2` +
  payload + `0xAA`; độ dài payload tại offset `0x0C` (giá trị 8 cho A1 thường).

⇒ Với COM, trỏ app vào **slave PTY** (Windows: cần com0com/virtual COM pair; Linux
không chạy được DCP680.exe vì không có Wine). Mock dưới đây phục vụ phân tích offline
và test decoder; nó không giả lập USB HID ở mức kernel (cần driver ảo trên Windows).

## Files

| File | Vai trò |
|---|---|
| `mock_transport.py` | PTY mock peer, 3 mode: `zac-dsp`, `dcp680-com`, `raw` |
| `mock_pty_test.py` | self-test offline: mở slave PTY, gửi request ZAC 24B, kiểm reply |
| `mock_test.log` | log lần chạy self-test (không phải log thiết bị thật) |

## Dùng

```bash
python3 mock_transport.py --mode zac-dsp --log mock_zac.log
# in ra: PTY slave: /dev/pts/N (symlink ./dcp680_tty). Ctrl-C để dừng.
# decoder ZAC đọc/ghi qua /dev/pts/N hoặc ./dcp680_tty
python3 ../usart2-decoder/u2dec.py --raw <raw> ...   # hoặc công cụ tự viết mở slave PTY

# DCP680 host protocol (A1/A2):
python3 mock_transport.py --mode dcp680-com --log mock_dcp.log
#   chỉ log frame; muốn trả lời, cung cấp --canned-reply frames.hex
#   (mỗi dòng 1 frame hex) hoặc --reply-dcp (mirror chung, CHƯA xác minh)
```

## Mode `zac-dsp`

- Nhận frame MCU→DSP: `5A 5A 5A EE 51 01 03 grp p2 p3 flag 08 d0..d7 p2 p3 xor AA` (24B).
- Trả frame DSP→MCU: `7F 7F 7F` + 17 byte; byte cuối `5A`, byte trước là `status`
  (`--status`, mặc định `0x00`; `0x20` để test bit 0x20).
- Tất cả byte nhận/ghi được log `RX ...`, `ZAC_REQ ...`, `ZAC_REPLY ...`.

## Mode `dcp680-com`

- Quét `68 68 68 EE`, gom tới `AA`, log `DCP_REQ ...`.
- Reply: `--canned-reply` (khuyến nghị — dùng frame response hợp lệ đã biết) hoặc
  `--reply-dcp` (mirror `68 68 68 EE 53 ... 08 ... AA`, **unverified**, chỉ để thử).
- Không có kết nối ra ngoài PTY; không mở `/dev/ttyS*`.

## Ghi chú an toàn

- Không dùng mode nào với cổng COM thật hay USB thật.
- `mock_pty_test.py` chỉ giao tiếp với `mock_transport.py` qua `/dev/pts/N` nội bộ,
  đã chạy PASS (log trong `mock_test.log`).
- Frame ZAC reply lấy theo mô tả parser trong `usart2-decoder/README.md`; status bit
  `0x20` là **unverified (peer)**.
