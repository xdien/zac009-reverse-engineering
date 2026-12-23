# ZAC-009 — USB HID dùng cho tương thích bình thường

Chỉ là tái dựng tĩnh từ ZIP. Không có USB capture, lệnh gửi thật, hoặc thiết bị kết nối. Địa chỉ là VA Thumb đã bỏ bit 0, trừ khi ghi rõ là con trỏ. Listing Ghidra có sẵn: `../verified-run/evidence/listing.tsv` (cột `address`); pseudocode cùng thư mục `decompiled/`. `evidence/facts.json` và `evidence/fixtures.json` do script kiểm tra độc lập trên ZIP.

## G1 — định danh và hai chiều HID (tin cậy cao)

Cả boot/app: USB `bcdUSB=0200`, VID:PID `0483:5750`, `bcdDevice=0200`, EP0 64 B; config 41 B, một interface 0, class HID `03`, subclass/protocol 0, HID v1.10. Manufacturer/product đều `Audio_Equipment`, language `0409`, chỉ số serial 3, không cố định giá trị serial trong tài liệu. Cùng định danh không phân biệt được boot với app. Đây là giao diện điều khiển HID, không phải interface USB Audio streaming.

| Descriptor | Boot | App |
|---|---|---|
| Device / config / report | `0x08003D78 / 0x08003D8A / 0x08003DB3` | `0x0800C46C / 0x0800C47E / 0x0800C4A7` |
| Interrupt IN `0x82` (thiết bị → host) | `0x08003DA5` | `0x0800C499` |
| Interrupt OUT `0x01` (host → thiết bị) | `0x08003DAC` | `0x0800C4A0` |

Cả hai endpoint: 64 B, `bInterval=1`. Report descriptor 33 B, usage page `8C`, Input usage `03`, Output usage `04`, 64 × 8 bit mỗi chiều, không có Report ID trên dây. Nếu API host yêu cầu một byte Report ID bằng 0 ở đầu buffer, byte đó thuộc API, không thuộc dữ liệu 64 B. Đường đã xác nhận là interrupt OUT/IN, không suy diễn tương đương qua control `SET_REPORT`/`GET_REPORT`.

**Chứng minh callback từ code lẫn bảng:** IRQ vector slot 36 (IRQ 20). Boot `0x08002E80 → 0x08002DC4 → 0x080006EC`; app `0x08007FFC → 0x08009F00 → 0x08005978`. Dispatcher lấy EP ở ISTR và đọc EPnR, dịch trái 16 để thử bit 15 (`CTR_RX`), dịch trái 24 để thử bit 7 (`CTR_TX`). Nhánh RX lấy `RX[ep-1]`; TX lấy `TX[ep-1]`. Các bảng được dựng lại từ scatter startup, không suy hướng từ tên hàm:

| Hướng / EP | Boot: lệnh nạp → slot RAM → con trỏ Thumb | App: lệnh nạp → slot RAM → con trỏ Thumb |
|---|---|---|
| RX / 1 OUT | `0x08000746 → 0x20000078 → 0x08000E89` | `0x080059C6 → 0x20000084 → 0x08006199` |
| TX / 2 IN | `0x08000770 → 0x20000060 → 0x08000EB9` | `0x080059EC → 0x2000006C → 0x080061C9` |

```text
# App, rút gọn từ listing (không phải mã nguồn)
if EPnR & 0x8000: clear_CTR_RX(); call [0x20000084 + 4*(ep-1)]
if EPnR & 0x0080: clear_CTR_TX(); call [0x20000068 + 4*(ep-1)]
```

`0x08006198`: đọc 64 B từ PMA offset logic `0x98` (`0x080061A0 → 0x08007BA0`), rearm EP1 rồi đưa từng byte vào collector `0x08007D78` với source 0 (`0x080061B6`). Boot tương đương `0x08000E88 → 0x08001C7C`. App main gọi `0x080097A4` tại `0x0800C21C`; boot xử lý tại `0x080027A4`. App TX `0x0800982C` gọi `0x0800A174` với PMA offset `0x118` và `0x08008BD0(2)`; callback `0x080061C8` xóa buffer padding 64 B. Boot `0x0800282C` và `0x08000EB8` tương ứng. App builder chia khung dài theo 64 B; padding zero ở chunk cuối thiếu byte, không thêm report nếu đủ bội 64. RX là byte stream qua các report, không reset collector ở mỗi ranh giới report.

## G2 — khung dài ứng dụng (tin cậy cao)

| Offset (0-based) | Trường |
|---|---|
| 0–3 | `77 77 77 EE`: app đếm `77` tại `0x08007DCA`, kiểm `EE` ở `0x08007DD8` và đúng 3 ở `0x08007DEE`; boot `0x08001CF2–0x08001D10`. |
| 4 | `A1` điều khiển/ghi, `A2` truy vấn/thao tác (không mặc định chỉ đọc); reply `51` ACK ghi, `53` dữ liệu/trạng thái, `52` lỗi xác thực định dạng. |
| 5 | Địa chỉ logic. App đối chiếu với `0x20000227` (`0x08007E4C–0x08007E56`); startup `01`, có thể khôi phục từ EEPROM offset `0x14` (`0x08006BC4`). Không suy ra giá trị trên máy cụ thể. |
| 6 | Với `03/04` là bộ chọn preset/slot (0 là vùng hiện hành trong các nhánh đã phân tích); dispatcher truyền trong r0 và chuẩn hoá ngoài 0–6. |
| 7 | Group; r1. |
| 8 | Opcode với group `09`; chỉ số khối/kênh với `03/04`; r2. |
| 9 | r3: record index ở `A1/03,04`; selector `77` cho nhánh chỉ đọc khối ở `A2/03,04` trong phạm vi slot/index hợp lệ đã phân tích. **Không phải offset 10** như ghi chú sơ bộ: `0x080097EC` nạp r3 từ `[r5,#0x9]`, `0x08008092/0x080081FC` so sánh r3. |
| 10–11 | Echo; chưa đặt tên. R6 được truyền thêm vào A1 từ offset 10. |
| 12–13 | Độ dài payload `N`, uint16 LE. |
| 14…13+N | Payload. |
| 14+N | XOR các byte `[4,14+N)` (bao gồm header sau sync và payload). `0x08005B2C`, `0x0800983C–0x0800987C`; boot `0x08000848/0x0800282C`. Không phải CRC hoặc xác thực mật mã. |
| 15+N | `AA`. Tổng `N+16`, không tính USB padding. |

App `0x080097A4` kiểm XOR/`AA`, sao chép byte 5–11 sang reply, rẽ `A1 → 0x0800A1A0`, `A2 → 0x0800802C`. Nhánh `52` tại `0x080097CA–0x080097D6` xảy ra trước copy header, không nên dùng các trường echo trên nhánh đó để ghép cặp request. Không liệt kê các giao thức phụ không cần cho đường HID bình thường.

| Giả thuyết | Kết luận tĩnh |
|---|---|
| CHS `68 68 68` | Không là sync của collector HID dài đã truy. |
| PXE `7C 7C 7C` | Không là sync của collector HID dài đã truy. |
| `5A 5A 5A EE` | Có thật trong code: viết bằng các immediate tại `0x0800990E` trở đi qua `0x08009A4C` (literal `0x40004400` tại `0x08009A6C`). Đó là TX USART2 mang record xuống ngoại vi, không phải sync host HID. Không thấy chuỗi liên tục trong dump cũng không phủ định code. |
| `0xCC` | Opcode `A2/09/CC`, không phải header. |

## G3 — thăm dò phiên và phiên bản (hành vi nhánh: cao; thứ tự host: chưa biết)

- `A2/09/CC` ở app: `0x08008536 → 0x08008638 → 0x0800878A`. Khi byte trạng thái `0x20000168` bằng 1 thì không phát phản hồi; nếu không, trả `53`, length 1, payload `00`. Không kiểm tra 8 byte zero ở nhánh này, không đặt cờ để mở phiên. Mẫu request 8 zero chỉ là fixture tương thích giả định, không phải yêu cầu bắt buộc. Main có ghi zero tại `0x0800C24C`; không suy diễn rằng host phải điều khiển cờ hoặc chờ một thời gian định trước.
- `A2/09/04` ở app: TBB `0x08008068`, mục 4 → `0x0800825E → 0x080085E8`; copy 11 B `MLPH-EV1.03` ở `0x08008000`; reply `53`. Không đi qua nhánh CC.
- Boot `0x08001BA4`: `09/CC` có điều kiện im lặng riêng (`0x08001C5A`); khi phát, `0x08001C0C` ghi đè length thành 0. `09/04` copy `boot-V1.02` ở `0x08001C16` nhưng cũng đi qua store length 0. Chuỗi boot là bằng chứng nội bộ, không phải payload trên dây theo đường đó.

`evidence/fixtures.json` chứa 5 mẫu tính offline (địa chỉ `01`, trường chưa dùng = 0). Ví dụ reply CC app chưa padding: `77 77 77 EE 53 01 00 09 CC 00 00 00 01 00 00 96 AA`. Không có timing, retry, handshake thứ tự của ứng dụng PC, hoặc tác dụng âm thanh nào được quan sát. Xem `commands.json` và `firmware_report.md` về các nhóm audio và tác dụng phụ đã biết.
