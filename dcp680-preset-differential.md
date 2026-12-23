# DCP680 preset — binary differential analysis (không thực hiện được động)

## Kết luận ngắn

**Không có preset sample offline** nào trong máy tại thời điểm audit và **không có
wine/wine64** để chạy `DCP680.exe`; do đó **không thể tạo baseline → sửa 1 tham số →
lưu → diff** như yêu cầu. File này ghi rõ bằng chứng đã kiểm tra, những gì suy ra
được từ static, và công cụ đã chuẩn bị sẵn (`dcp_preset_diff.py`) để chạy ngay khi có
file preset. **Không có kết quả differential nào được bịa.**

Trạng thái: **unverified-data** cho định dạng preset; không có `verified-dynamic-offline`.

## 1. Kiểm tra môi trường (đã chạy)

| Kiểm tra | Kết quả |
|---|---|
| `which wine wine64` | không có (exit 1, rỗng) |
| `find /home/xdien -iname "*.DCP68*" -o -iname "*DCP680*"` ngoài workspace | không có file preset/registry hive |
| workspace `zac-chs-re-ghidra/` | chỉ có `DCP680.exe`, disasm, Ghidra project, không có `.DCP68C`/`.DCP68AC`/`.DCP68MAP` |
| `input/` (ZAC) | `flash_64k.bin`, `flash_128k.bin`, `flash_size.bin`, `option_bytes.bin` — không liên quan preset CHS |

⇒ Không có cách offline nào tạo ra preset thật. Chạy app cần Windows/Wine + editor
dialog; máy không có Wine và không được cài đặt/kết nối thiết bị.

## 2. Bằng chứng static về preset file của CHS DCP680

Từ strings + xref trong `DCP680.exe` (đã quét `dcp_strings.py`/Ghidra):

| Bằng chứng | Ý nghĩa | Confidence |
|---|---|---|
| Chuỗi `DCP6800_ALLFile_2.0`, `DCP6800_File_2.0`, `DCP6800_Map`, `DCP68AC`, `DCP68C`, `DCP68MAP` | tên/định dạng file preset & map của DCP680 | verified-static (có string); **format byte chưa biết** |
| Registry `Software\DCP680_2.exe\PC_File`, `Software\DCP680_2.exe\Line_Set`, `Software\DCP680_2.exe\DspMcu`, `Software\DCP680.exe\USB` | lưu đường dẫn file preset gần nhất / cấu hình COM-DSP / USB | verified-static |
| Chuỗi lỗi: `Save presets file error!`, `Read all presets file error!`, `Save the current Presets file?`, `Have been the same machine preset name!`, `The machine preset name can not be all spaces!`, `The machine preset name can not be empty!`, `Please enter the preset name` | app thực sự có Save/Load **machine preset** file | verified-static |
| `Save As Machine Preset`, `Load Machine Preset`, `Delete Machine Preset` | menu/command preset | verified-static |
| MFC Serialize (`CArchive`/`Serialize`) | không tìm thấy import; preset file có thể do code tự ghi (fwrite/WriteFile) — **chưa xác định** | unverified |
| String đuôi/tiêu đề `DCP6800_ALLFile_2.0` gợi ý header phiên bản kiểu text (magic + version) | giả thuyết, chưa đọc code save/load | unverified-data |

Không đọc được code save/load trong thời lượng audit này; chưa xác định được magic,
layout file, endian của preset. Vì vậy ngay cả khi có file mẫu, cần thêm bước xác định
vị trí 296B trong file (hoặc so sánh hai file để tự tìm vùng thay đổi).

## 3. Công cụ sẵn sàng: `dcp_preset_diff.py`

- `python3 dcp_preset_diff.py baseline.bin cand1.bin [cand2.bin ...]`
- In từng dải byte khác nhau (offset, old/new hex), tự chú thích field nếu file đúng
  **296 byte** (một block bank 296B) theo layout ở `dcp680-296-buffer-map.md`.
- `--selftest`: kiểm tra engine diff trên byte tổng hợp (đã chạy PASS); **không phải**
  kết quả preset.
- Quy trình khi có file preset thật (và/hoặc Wine):
  1. Lưu `baseline` (không đổi gì).
  2. Chỉ sửa **một** tham số (ví dụ Delay), lưu `p_delay`.
  3. `python3 dcp_preset_diff.py baseline p_delay` → ghi nhận dải đổi; lặp cho từng
     tham số: Gain, Mute, POL, EQ Q, HPF/LPF freq, filter type, slope, Compressor
     Threshold, Attack, Release.
  4. Nếu file preset không phải 296B: trước tiên tìm vùng 296B bằng cách diff 2 file
     cùng cấu trúc, sau đó dùng `--selftest`-style mapping trên offset tương ứng.
- Không kết nối thiết bị: script chỉ đọc file local.

## 4. Điều cần để hoàn tất task 4

1. Một file preset DCP680 (bất kỳ `.DCP68C`/`.DCP68AC`/`.DCP68MAP` hoặc tên từ
   `DCP6800_AllFile`), hoặc
2. Wine + chạy app offline để tạo baseline (chỉ khi được phép; không thiết bị), hoặc
3. Mở rộng static: tìm hàm `Serialize`/`WriteFile` xung quanh string
   `DCP6800_ALLFile_2.0` để decode layout file.
