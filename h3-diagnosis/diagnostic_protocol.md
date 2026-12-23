# ZAC-009 — quy trình chẩn đoán CHỈ ĐỌC, có thể huỷ (H3)

## 0. Mục tiêu và giới hạn tuyệt đối

- Chỉ dùng các lệnh đọc đã được chứng minh tĩnh là chỉ đọc trên app `MLPH-EV1.03`: `A2/09/04` (version), `A2/09/02`, `A2/09/05`, `A2/09/06`, `A2/09/15`, `A2/09/34`, `A2/09/40`, và đường đọc RAM bank `group 03 / selector 0x77` (block 0…4) hoặc `group 04 / selector 0x77` (block 0…9).
- **Không gửi bất kỳ khung A1 nào**, không ghi/save/apply/reset, không gửi lệnh đổi mode/volume/gate, không gửi lệnh factory/reset, không ghi EEPROM. Quy trình này không gửi lệnh; nếu thực hiện sau này, chỉ dùng các opcode đọc ở trên.
- Có thể huỷ bất cứ lúc nào bằng cách ngừng gửi request; không cần lệnh “undo”. Không thay đổi cấu hình âm thanh, EEPROM, GPIO PB9 hay luồng USART2.
- **Không dùng `backup_live.py` hiện tại để đọc bank.** Script đó đặt byte8 (index) cố định `0x03/0x04` thay vì số block, nên 10 “block 04” thực chất là block 4 lặp 10 lần (cả 10 reply echo index `04`, selector `77`, payload giống nhau). Quy trình dưới đây yêu cầu index đúng bằng block và phải kiểm echo.

## 1. Khung request chỉ đọc (không payload)

Khung dài 16 byte khi không có payload (byte offset từ 0):

| Offset | Bytes | Ý nghĩa |
|---|---|---|
| 0–3 | `77 77 77 EE` | sync cố định |
| 4 | `A2` | kiểu request đọc |
| 5 | địa chỉ logic hiện hành, hiện là `01` | nên đọc lại bằng `09/15`, không mặc định từ export cũ |
| 6 | `00` | slot 0 (chỉ dùng slot hiện hành) |
| 7 | `09` / `03` / `04` | group |
| 8 | opcode/index | với group 09 là opcode; với group 03/04 là **số block cần đọc** |
| 9 | selector | `00` cho group 09 reads; **`77`** cho bank 03/04 RAM reads |
| 10–11 | `00 00` | echo; giữ 0 |
| 12–13 | `00 00` | length payload = 0 |
| 14 | XOR byte 4…13 | checksum |
| 15 | `AA` | terminator |

Reply hợp lệ: type `53`, echo đúng address/slot/group/index/selector, đuôi `AA`, XOR đúng, payload bắt đầu offset 14. Độ dài payload kỳ vọng:

- `09/04`: 11 byte, phải đúng `MLPH-EV1.03` (làm bước mở đầu/session).
- `09/02`, `09/05`, `09/06`: 8 byte.
- `09/15`, `09/34`: 1 byte.
- `09/40`: 50 byte.
- `03/index` với selector `77`, index 0…4: 288 byte/block.
- `04/index` với selector `77`, index 0…9: 296 byte/block.

**Kiểm tra bắt buộc mỗi reply bank:** index trong echo phải bằng index đã gửi. Nếu cả 10 reply đều echo `04` hoặc payload giống nhau, đó là lỗi request/script (cần sửa index), không phải dữ liệu 10 output. Có thể dùng `python-zac009` `ReadOnlyClient.read_block(group, index)` (hàm này đặt `Frame(..., group, index, selector=0x77)` đúng) hoặc tự dựng frame với byte8 = số block. Chỉ đọc version trước trong cùng session.

## 2. Trình tự thực hiện (chỉ đọc)

### Bước 0 — Chuẩn bị và ghi nhận phiên

- Ghi timestamp, serial/VID-PID nếu có, node HID; không gửi A1.
- Đọc `09/04` → xác nhận version `MLPH-EV1.03`.
- Đọc `09/15` → ghi địa chỉ logic; nếu khác `01`, dùng giá trị trả về cho byte5 của các request sau (không tự đổi địa chỉ).

### Bước 1 — Snapshot global cơ bản (không thay đổi gì)

Đọc lần lượt và lưu nguyên payload + echo:

1. `09/02` (G0: mode, `G0+2`, …)
2. `09/05` (G1: word0, +2/+5/+6 gate, …)
3. `09/06` (G2)
4. `09/34` (preset metadata)
5. `09/40` (50 byte bảng opaque; ghi rõ toàn 0 hay có byte khác 0)

### Bước 2 — Đọc đúng toàn bộ bank 04 (và 03 nếu cần)

- Với `i = 0..9`: gửi `group=04`, `index=i`, `selector=0x77`, length 0. Kiểm echo index=`i`, selector=`0x77`, length=296.
- Lưu mỗi block 296 byte; xuất bảng `r31+0`, `r31+1`, `r31+2` (u16 LE), `r31+4`, `r31+6`, `r31+7` cho từng logic block 0…9. Đây là snapshot **theo output** đầu tiên sau khi sửa lỗi lặp block 4.
- Tuỳ chọn: `group=03`, `index=0..4`, `selector=0x77`, kiểm echo index tương ứng, length=288. Không dùng kết quả bank 03 để kết luận mute nếu chưa có consumer.

### Bước 3 — Quan sát thụ động 60 giây khi amplifier đang phát nhạc

Mục tiêu: xem `r31+0`, `r31+6`, `r31+2` hoặc global có đổi theo thời gian/trạng thái phát hay không, **không tác động điều khiển**.

- Không nhấn phím chức năng/volume/mode trong lúc đo. Lý do firmware: đường phím mode có ghi EEPROM `0x0390`, đường USART1 volume có ghi EEPROM `0x0398`; nhấn phím sẽ phá điều kiện “không đổi EEPROM”.
- Lặp tối thiểu 6 lần cách nhau khoảng 10 giây (tổng ~60 giây):
  - đọc `09/02`, `09/05`, `09/06`;
  - đọc đủ 10 block `04/index` selector `77`, kiểm echo từng block; ghi lại bảng r31.
- Nếu muốn giảm tải, có thể đọc global mỗi 2 giây và đọc full bank mỗi 10–15 giây. Giữ khoảng nghỉ giữa các đợt; không polling dồn dập trong lúc có thao tác phím.
- Ghi nhận: byte nào đổi giữa các lần, đổi ở block nào, đổi có quay lại không, và có trùng sự kiện phát nhạc/tạm dừng không. Không gửi lệnh để tạo sự kiện.

### Bước 4 — Quan sát bảng resend `09/40` trong 30 giây

- Đọc `09/40` mỗi giây, 30 lần, khi amplifier đang phát; lưu 50 byte mỗi lần.
- Ghi lại nếu có byte khác 0 xuất hiện rồi biến mất.
- **Lưu ý diễn giải:** firmware không đọc/giảm/kiểm 50 byte này sau khi load; nó chỉ load EEPROM `0x0355`, trả qua USB đọc và khi ghi `A1/09/40` thì phát lại r31 block 0…5. Vì vậy bảng toàn 0 **không chứng minh** “không output nào chờ peer”; chỉ ghi nhận trạng thái bảng. Không dùng nó làm kết luận pending/resend duy nhất.

### Bước 5 — Chỉ quan sát sự kiện tự nhiên, không chủ động tạo

- Nếu có sự kiện tự nhiên ngoài ý muốn (peer status đổi, USB suspend/resume, nguồn/đường tín hiệu thay đổi do người dùng bình thường), có thể đọc lại global `02/05/06` trước/sau nếu không can thiệp trạng thái.
- Không chủ động nhấn volume/mode, không reset, không rút/cắm nguồn, không gửi A1 để “thử”. Nếu muốn thử đổi mode/PB8 sau này, phải tách thành đợt có cho phép rõ ràng vì có thể ghi EEPROM (phím/USART1) hoặc đổi đường ra loa.

## 3. Cách đọc kết quả và đối chiếu firmware

| Quan sát | Đối chiếu firmware | Kết luận an toàn |
|---|---|---|
| `G0+0=2` giữ nguyên ở mọi lần đọc | Mode 2 bật PB9 tại `0800A102`; default factory là 4; PB8 có thể ép mode 2 chỉ RAM | Mode 2 là nguồn khác default; có thể đã lưu EEPROM hoặc PB8 đang giữ. Không tự khẳng định BT/AUX. |
| `G0+0` đổi 2 ↔ giá trị khác không có lệnh ghi | PB8 override `0800C324`–`0800C37A` phục hồi sau >500 tick khi PB8 thả | Gợi ý PB8/nguồn ngoài; không đủ đo nếu không đo chân. |
| `G1+6=1` ổn định | Startup ép 1 tại `08006F5C`; gate chỉ zero tạm trong switch/bulk/USART1 resend | Gate đang mở; không phải trạng thái chờ peer. |
| Bắt gặp `G1+6=0` thoáng qua | `0800A0D0`/`0800A134`, `080089F6`/`08008A3E`, `0800B804`/`0800B890` zero/khôi phục trong cùng hàm | Có thể đang chuyển mode/bulk/resend do tác nhân ngoài; đọc lại sau vài giây. Nếu 0 kéo dài, startup chưa chạy hoặc có USB A1/09/05 ghi byte6=0 (không do quy trình này). |
| `G1 word0=66` và không đổi | Trần nhánh tăng `0800B4E4` là `0x42=66`; default factory 60 | Đang ở trần master/global scalar; không map trực tiếp sang r31+2. |
| `r31+2` khác nhau giữa 10 block | Đường USART1 ghi trực tiếp ×10; clamp phím 600; không có đường G1→r31+2 | Đã có snapshot theo output đúng; so với export cũ. |
| `r31+0`/`r31+6` khác nhau | Chỉ copy/serializer, không test bit trong MCU | Ứng viên byte peer; không gọi chắc là mute/enable. |
| `09/40` có byte khác 0 | Bảng opaque, không consumer MCU | Ghi nhận thay đổi; không kết luận pending nếu chưa có tài liệu peer. |

## 4. Tính khả nghịch và cách dừng

- Các nhánh đọc chỉ copy RAM sang buffer TX USB; không gọi `08006B48` (EEPROM write), không gọi `080098EC` (phát USART2/apply), không chạm GPIO PB9/PB8, không đổi G0/G1/G2. Chúng có update cờ phiên/collector tạm thời (`frame-ready`, bộ đếm hoạt động) nhưng không lưu cấu hình; khi ngừng đọc, cờ tự hết theo bộ đếm main.
- Vì collector tạm bỏ qua xử lý phím trong lúc có cờ hoạt động, không đọc dồn dập trong lúc nhấn phím; sau lần đọc cuối nên chờ vài giây trước khi dùng phím bình thường. Không cần gửi lệnh clear.
- Huỷ/abort: dừng gửi request ngay; nếu reply sai type `53`, sai XOR/echo/length, hoặc thiết bị không phản hồi, đóng phiên đọc và không thử lệnh khác (đặc biệt không thử A1/write). Có thể mở lại phiên và đọc version `09/04` lại.
- Toàn bộ quy trình không gửi A1, không ghi/save/apply/reset; không làm thay đổi trạng thái amplifier. Chỉ đọc và quan sát.
