# DCP680 GUI event handlers → tham số

Đối tượng: `DCP680.exe` (CHS, PE32 i386, MFC tĩnh bản ANSI, **debug build** — có
CodeView `NB10`, `F:\M680_3\Audio\Debug\DCP680.pdb`). Phân tích tĩnh hoàn toàn bằng
Ghidra 12.2.1 (`scripts/DcpRefs.java`) + resource parser (`dcp_dialogs.py`).

Không chạy app (không có wine), không kết nối thiết bị.

Confidence dùng trong file: `verified-static`, `unverified-data`, `unverified-peer`.

---

## 1. Transport của app (quyết định mock ở task 5)

| Bằng chứng | Kết luận |
|---|---|
| Imports `SETUPAPI` (`SetupDiGetClassDevsA`, `SetupDiEnumDeviceInterfaces`, `SetupDiGetDeviceInterfaceDetailA`, `SetupDiDestroyDeviceInfoList`), `HID.DLL` (`HidD_GetHidGuid`, `HidD_GetAttributes`) | app có đường **USB HID** |
| Imports `KERNEL32`: `CreateFileA`, `SetupComm`, `GetCommState`, `SetCommState`, `SetCommTimeouts`, `WaitCommEvent`, `PurgeComm`, `ClearCommError`, `BuildCommDCBA`, `ReadFile`, `WriteFile` | app có đường **COM serial** |
| Registry string: `Software\DCP680.exe\USB`, `Software\DCP680_2.exe\DspMcu`, `Line_Set`, `PC_File` | cấu hình lưu trong registry |
| Dialog 144/270 "Link": control id **1888** (`COM`), **1799** (`WIFI`), **1798** (`USB`) | người dùng chọn kiểu liên kết |
| `FUN_0043fc80` dựng khung `68 68 68 EE A1/A2 ... AA` vào buffer `0x81CE00`, byte cuối `0xAA` tại `0x81CF3B`; `DAT_0081CE0C=8` (độ dài payload 8) | giao thức trên transport là khung A1/A2 |

⇒ DCP680 dùng **COM hoặc USB HID** (chọn trong dialog Link). Vì vậy mock transport
phải giả lập ít nhất một **COM/PTY** (app mở `\\.\COMx` / `CreateFileA`) và ghi chú
đường HID; xem `dcp680-mock/`. **verified-static**.

## 2. Resource dialog (27 dialog, 1107 control) — các dialog liên quan

| ID | Tiêu đề / đặc điểm | Controls | Ghi chú |
|---:|---|---:|---|
| 108 | template EX, `sz=7900`, `cdit=153` (resource gốc 153 control; JSON parse còn 127 id) | 127 id trong msg map | **CH1..CH8 `Limiter &&Compression`**; nhãn `Level`, `Ratio`, `At.Time`, `Re.Time`; `Source`; `NoiseGate` |
| 136 | EX `sz=15172`, 339 control | – | template lớn; không tìm thấy message map |
| 522 | EX `sz=6720`, 163 control | – | không tìm thấy message map |
| 382 | EX `sz=13528`, 297 control | – | không tìm thấy message map |
| 144 / 270 | Link / 软件升级 | 5 / 14 | **USB/COM/WIFI** (id 1798/1799/1888) |
| 653 | 346 control, 11 id | 11 | map `0x7C4128` (13 entry, ids 2704..2715) |
| 109 | Lock | 7 | map id 1222 |
| 30721 | New | 5 | map `0x7D4E90` id 100 |

Giới hạn đã biết: `ThresholdDlg` không xuất hiện như chuỗi; `Slope`/`Compressor`
riêng không có string; chỉ có title `CHn  Limiter &&Compression`.

## 3. Dialog 108 — message map `0x7BE970` (127 entry) → handler

`dcp_msgmap_scan.py` tìm được bảng `AFX_MSGMAP_ENTRY` tại `0x7BE970`; 127/127 control
id khớp resource dialog 108. Handler trong bảng là **thunk 5 byte** (`jmp`), đã resolve
(`dcp_pfn_list.py`, `dcp_stub_scan.py`): wrapper riêng cho từng control, bên trong đẩy
**channel index 0..7** rồi gọi một hàm dùng chung. Các hàm dùng chung (verified-static):

| Nhóm control id | Loại control (template) | Handler dùng chung | Channel idx | Wrapper range |
|---|---|---|---:|---|
| 5620–5627 + 5650–5657 | edit + spin (cột trái, hàng `Level`) | `FUN_0043a500(idx)` ← thunk `0x4042F0` | 0..7 | `0x43a690..0x43a8c0` |
| 5630–5637 + 5660–5667 | edit + spin (trái, `At.Time`) | `FUN_0043a910(idx)` ← `0x4022A2` | 0..7 | `0x43aa00..0x43ac30` |
| 5700–5707 + 5710–5717 | edit + spin (trái, `Re.Time`) | `FUN_0043ac80(idx)` ← `0x401BBD` | 0..7 | `0x43ad70..0x43afa0` |
| 5640–5645 | combo (code=1, CBN_SELCHANGE) | **cùng** `FUN_0043ac80(idx)` ← `0x401BBD` | 0..5 | `0x43aff0..0x43b180` |
| 9130–9135 | combo | `FUN_0043b5b0(idx)` ← `0x403ABC` | 0..5 | `0x43b6e0..0x43b870` |
| 9500–9507 + 9540–9547 | edit + spin (cột phải, `Level`) | `FUN_0043b8c0(idx)` ← `0x403F53` | 0..7 | `0x43bbc0..0x43bdf0` |
| 9520–9527 + 9560–9567 | edit + spin (phải, `At.Time`) | `FUN_0043be40(idx)` ← `0x404B47` | 0..7 | `0x43c060..0x43c290` |
| 9530–9537 + 9570–9577 | edit + spin (phải, `Re.Time`) | `FUN_0043c2e0(idx)` ← `0x405592` | 0..7 | `0x43c510..0x43c740` |
| 9510–9517 + 9550–9557 | edit + spin (phải, `Ratio`) | `FUN_0043c790(idx)` ← `0x404E76` | 0..7 | `0x43ca20..0x43cc50` |
| 2059, 2060 | edit + spin (`NoiseGate`) | `FUN_004ae050(id)` ← `0x402B35` | – | id 2059/2060 |
| 2063 | combo (`Source`?) | wrapper `0x43a420` (code=1, rỗng/không thấy call) | – | – |

(Chi tiết từng entry: `dcp_stub108.out`, `dcp_map108_groups.py`.)

Bố cục template 108 (tọa độ từ `dcp_dialogs.json`): 8 groupbox `CHn Limiter &&
Compression`; mỗi box có 2 cột edit, 4 hàng nhãn ngoài lề `Level` (y=47), `Ratio`
(y=74), `At.Time` (y=100), `Re.Time` (y=126). **Suy luận** (chưa có code chứng minh
tên cột): cột trái (5620/5630/5700) = Limiter (Level/At.Time/Re.Time); cột phải
(9500/9510/9520/9530) = Compressor (Level/**Ratio**/At.Time/Re.Time). Chỉ cột phải có
`Ratio` ⇒ hợp lý với compressor; độ tin cậy inference, không phải verified.

Hành vi đã đọc của vài handler dùng chung:
- `FUN_0043a500(idx)` (`0x43a500`): lấy `GetDlgItem` control `0x1612+idx` (5650..5657 /
  5660..5667 nhóm spin) + control `0x9D1+idx` (2513..2520 — static hiển thị), đọc giá
  trị, so với giới hạn trả về bởi `0x403CEC` (hàm clamp/limit), ghi lại control.
  ⇒ đây là handler **sync/clamp giá trị edit ↔ spin ↔ label** cho từng kênh.
  Chưa nối tới offset record 296B cụ thể (chưa thấy chỗ handler ghi field object).
- `FUN_0043a910`/`FUN_0043ac80` tương tự với cặp control khác (xem decomp
  `dcp_108_ddx.txt`, `0x43a910`/`0x43ac80`). Các ID spin/edit được dùng lại trong
  thân handler là bằng chứng chúng thuộc cùng one channel.

Chưa chứng minh: handler của dialog 108 ghi vào object field nào rồi field đó chép
vào `r34/r35` hay không. Vì vậy mapping "control → offset 296B" **không** được đánh
dấu verified.

## 4. Các control được hỏi nhưng KHÔNG tìm thấy message map

Các dialog 136/382/522 được tạo bằng `CDialog` thuần trong `FUN_00458920`
(`0x44010C(136,...)`, `0x4403AC(382,...)`, `0x440070(522,...)`) — tức chúng **không**
phải CVirtual/CWnd có `BEGIN_MESSAGE_MAP` tìm được trong `.rdata`; `dcp_msgmap_scan.py`
quét toàn ảnh chỉ ra 60 map, **không map nào** chứa id điều khiển của 136/382/522.

Kết quả theo từng tham số được hỏi:

| Tham số | Bằng chứng hiện có | Handler GUI | Trạng thái |
|---|---|---|---|
| Delay | `FUN_004b4830` (đọc `obj+0x1e68`, in `%0.1fms` → r31+4); `FUN_004d9d00` (`%0.3fMS`) / `FUN_004da180` (`%0.0fCM`) trên class khác (`+0x150/+0x158/+0x178`) | không tìm thấy handler | **unverified** (mới có formatter/save) |
| POL | string `POL` `0x7BFE98` trong bảng cột report `FUN_00443360` | không tìm thấy | **unverified** |
| Mute | `FUN_004b4510` kiểm `obj+0x1e64` (dword) → nếu ≠0 in `0.0dB`; save r31 dùng `0x1e64` ở bank 288 nhưng **không** thấy ở 296 r31 (chỉ GIÁN TIẾP qua `FUN_004b16e0`) | không tìm thấy | **unverified** (semantic gợi ý) |
| Gain | `FUN_004b4510`: đọc `obj+0x1e62` (u16) ×`0.1` −`60.0` in `%0.1fdB`; `FUN_004b38e0` chép 0x1e62 → 296B r31+2 (`0xFA`) | không tìm thấy | **verified-static** cho data path; GUI handler **unverified** |
| EQ Q | `FUN_004b4050` chép 8B/band từ `thunk_FUN_004bb4a0(band)` → band record; formatter `FUN_00477cb0` `%0.2fOct` đọc `filter+0x818`; chưa nối `0x818` với band+4 | không tìm thấy | **unverified** |
| HPF/LPF freq | `0x4b3a70` lấy getter `0x4794b0` (filter+0x7f8) → r32+0/+4; clamp 1000/20000 (`0x43f8e0`) | không tìm thấy | **verified-static** (data path) / handler unverified |
| filter type | getter `0x478610` (filter+0x820) → r32+2/+6; enum `Link_Ril/Bessel/Butter_W` (`FUN_00477ee0`) | không tìm thấy | **verified-static** (enum + data path) |
| slope / oct | getter `0x478650` (filter+0x824) → r32+3/+7; 7→6; formatter `0x478080` (6/12dB/Oct) hoặc `FUN_00478180` (mode0 12..48dB/Oct, mode1 12/24); enum chính xác của r32 unverified | không tìm thấy | **verified-static** (getter/clamp); enum nhãn unverified |
| Compressor Threshold | nhãn `Level`/`Threshold`; dialog 108 group `Level` edit ids 9500.. (suy luận); report header `Threshold` (`0x7BFE64`); map `0x7BE970` handler `FUN_0043b8c0(idx)` | có handler (wrapper ↔ shared) | control group **verified-static**; field offset **unverified** |
| Attack / Attack time | nhãn `At.Time`; dialog 108 ids 5630 (trái), 9520 (phải); handler `FUN_0043a910`/`0x43be40`; report header `Attach` (`0x7BFE5C`, lỗi chính tả trong binary) | có handler | control group verified; offset unverified |
| Release | nhãn `Re.Time`; dialog 108 ids 5700 (trái), 9530 (phải); handler `0x43ac80`/`0x43c2e0`; header `Release` (`0x7BFE50`) | có handler | control group verified; offset unverified |

Các string source code (chỉ để định vị, không có xref tuyệt đối trong build này):
`Level_Delay_Dlg.cpp` (0x8052A0), `MuteStatic.cpp` (0x805470), `Adv_Seting.cpp`
(0x803224), `Filter.cpp` (0x804DA0), `Effect_Data.cpp` (0x804CC8), `DataDefine.cpp`
(0x7BFB58), `ProgramDlg.cpp` (0x805600), `OutputDlg.cpp` (0x805540), `InPutDlg.cpp`
(0x8050B4), `DataViewDlg.cpp` (0x804B6C), `InMode_Dlg.cpp` (0x805018), `ReMap_Dlg.cpp`
(0x805628). Không tìm thấy string `ThresholdDlg.cpp`/`InputDlg.cpp`.

## 5. Filter/format helper functions (đã decompile)

| Hàm | Việc làm | Field |
|---|---|---|
| `FUN_00477BA0` | in `%0.1fdB`/`0.0dB` cho EQ | `obj+0x808` (double ×0.1−?) — chi tiết xem `dcp_filter_getters.txt` |
| `FUN_00477CB0` | in `%0.2fOct` | `filter+0x818` |
| `FUN_00477EE0` | in `Link_Ril`/`Bessel`/`Butter_W` | `filter+0x820` |
| `FUN_00478080` | in `6dB/Oct`/`12dB/Oct` | `filter+0x824` (2 giá trị) |
| `FUN_00478180` | in `12..48dB/Oct` (mode0) hoặc `12/24dB/Oct` (mode1) | `filter+0x824` + `filter+0x840` |
| `FUN_004783B0` | in `Hi_Shf`/`Lo_Shf`/`PEQ` | `filter+0x7F0` |
| `FUN_004B4510` | in gain `%0.1fdB`, check mute `0x1e64` → `0.0dB` | `0x1e62`, `0x1e64` |
| `FUN_004B4830` | in time `%0.1fms`; `<100`: ×0.1, `>=100`: −90.0 | `0x1e68` |

## 6. Tóm tắt độ tin cậy

- **verified-static**: bảng dialog, message map 108, map control id → handler/wrapper,
  channel index, transport (COM/HID), data path 296B r31/r32/r34/r35/r36, enum filter
  type/slope, scaling gain/time, formatters.
- **unverified-data/static-suy-luận**: phân biệt cột Limiter vs Compressor; control
  ↔ record field của limiter/compressor; handler cho Delay/POL/Mute/EQ Q/HPF-LPF;
  dialog 136/382/522 dispatch.
- **không có**: `ThresholdDlg.cpp`, string `Slope`/`Compressor`; không có message map
  cho 136/382/522.
