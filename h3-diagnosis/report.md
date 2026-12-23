# ZAC-009 / MLPH-EV1.03 — chẩn đoán H3 (mode, PB9, G1, gate, r31, peer)

## 0. Phạm vi, nguồn và cảnh báo dữ liệu quan trọng

- Toàn bộ phân tích dưới đây là **ngoại tuyến**, chỉ đọc `input/flash_64k.bin`, `verified-run/evidence/listing.tsv`, `verified-run/evidence/decompiled/`, snapshot `python-zac009/export-01/` và bản sao snapshot hiện tại `h3-diagnosis/hardware-snapshot.json` (chép từ `/tmp/backup-live-manifest.json`, không phải lệnh gửi mới). Không có truy cập phần cứng, mạng, USB/UART, không gửi lệnh đọc/ghi, không sửa firmware, EEPROM hay export.
- Firmware: `input/flash_64k.bin` SHA-256 `97a5085c2266c5662e2079731440930fd150f8213fad218578b5ded06b4b2386`; listing `verified-run/evidence/listing.tsv` SHA-256 `1deaab52a0a4216a66aa8f60d0e21c4063084e680429b2758cc53d6fd53a6819`. Địa chỉ trong báo cáo là VA Thumb/byte trong image, không phải offset file.
- **Cảnh báo bắt buộc phải đọc trước mục 5:** file `backup_live.py` gửi frame group `04` nhưng đặt byte8 (index) cố định = `0x04` cho cả 10 lần đọc, nên 10 “block” nhận được thực chất là **cùng block index 4 lặp 10 lần**. Bằng chứng: cả 10 reply đều echo group `04`, index `04`, selector `0x77`; cả 10 payload 296 byte có cùng hash; payload trùng khớp từng byte với block 4 của `export-01`. Vì vậy các kết luận kiểu “r31+0=1 cho cả 10 output”, “r31+6=0 cho cả 10 output” từ snapshot hiện tại **không có giá trị theo từng output**. Chỉ dữ liệu global `09/02,05,06,15,34,40` và **riêng block 4** của snapshot hiện tại là hợp lệ; chín block còn lại chưa được đọc đúng. Chi tiết và frame đọc đúng ở mục 5.

Độ tin cậy được ghi rõ: **cao** = thấy trực tiếp trong listing/byte; **vừa** = suy luận từ đường mã đã truy; **thấp** = ứng viên chưa đủ nghĩa âm học.

---

## 1. Nguồn mode `02` so với default `04`

### 1.1 Default factory và trạng thái hiện tại

- Ba marker EEPROM được kiểm lần lượt tại `08006BEE` (`BA`), `08006C00` (`BB`), `08006C12` (`BC`). Chỉ cần một marker khớp là nhảy tới `08006CF0` → nhánh restore `08006E04`; không khớp cả ba mới đi tiếp nhánh fallback từ `08006C16`.
- Nhánh fallback tạo lại vùng tên/preset bằng vòng `08006C1C`–`08006C3A`, rồi đặt giá trị factory:
  - `08006C3C` `movs r0,#0x4`; `08006C3E` ghi `G0+0 = 4` (RAM `200019D8`).
  - `08006C44` ghi `G0+1 = 0`; `08006C5E` ghi `G0+3 = 0`.
  - `08006C48`/`08006C4A` ghi `G1 word0 = 0x3c = 60`; `08006C4C`/`08006C4E` ghi `G1+2 = 0x19 = 25`; `G1+3 = 0`, `G1+4 = 0`; `08006C58`/`08006C5A` ghi `G1+5 = 0x32 = 50`; `08006C5C` ghi `G1+6 = 1`.
  - `08006C62`–`08006C7E` ghi `G2 = 06 0C 0F 12 16 17 00 00`.
  - `08006C82`–`08006C8A` lưu 24 byte `G0..G2` vào EEPROM `0x0390`.
- Kết luận **cao**: mode mặc định do firmware factory tạo là **4**, không phải 2. Mode 2 là một trạng thái chọn được, có thể đến từ EEPROM `0x0390` hoặc từ override tạm RAM (mục 1.2).
- Snapshot hiện tại: `G0 = 02 00 03 00 00 00 00 00` → mode 2, `G0+2=3`; `G1 = 42 00 19 00 00 32 01 00` → word0 `0x0042=66`, `G1+2=25`, `G1+5=50`, `G1+6=1`; `G2 = 06 0C 0F 12 16 17 00 00` trùng factory. Các khác biệt rõ so với factory: `G0+0` 4→2, `G1 word0` 60→66; `G0+2` không phải hằng factory mà được khởi tạo/peer cập nhật lúc chạy (mục 6).

### 1.2 Các nguồn ghi/đọc `G0+0` và xref tới `0800A0C0`

| Đường | Địa chỉ chính | Ghi RAM / EEPROM / gọi switch |
|---|---|---|
| Startup sau peer-ready | `08008F24` set PC15; `08008F2A` đọc `G0+0`; `08008F2C` gọi `0800A0C0` | Không ghi EEPROM; mode lấy từ RAM đã restore |
| USB `A1/09/02` | `0800A57A`–`0800A634`; `0800A58E` ghi 8 byte vào G0; `0800A5FE` gọi `08006B48` lưu EEPROM `0x0390`; `0800A602`–`0800A614` so `G0+0/+1` cũ/mới; `0800A616` gọi `0800A0C0`; `0800A620` cập nhật cache `20000003` | Ghi EEPROM `0x0390`; nếu `+0` hoặc `+1` đổi thì mới chạy switch PB9; nếu không đổi vẫn gửi `09/r0` tại `0800A62A` |
| USART1 đặt mode trực tiếp | `0800B1BE` đọc mode cũ; `0800B24C` ghi mode mới; `0800B25A` gọi `08006B48` lưu `0x0390`; `0800B25E`/`0800B260` gọi `0800A0C0` | Ghi EEPROM `0x0390` |
| USART1 tăng/giảm mode | `0800B636`/`0800B63C` (giảm) và `0800B6AA`/`0800B6B0` (tăng); lưu `0x0390` tại `0800B64C`/`0800B6C0`; gọi switch tại `0800B652`/`0800B6C6` | Ghi EEPROM `0x0390` |
| Phím cục bộ | `08007090`; `080071A4` đọc mode; `080071AA`/`080071B0` ghi 1↔3; `080071BA` lưu 8 B `0x0390`; `080071C0` gọi `0800A0C0` | Chỉ đổi giữa 1 và 3; ghi EEPROM `0x0390` |
| Override PB8 | `0800C324`–`0800C37A`; mask `0x0100` tại `0800C328`; `0800C32A` gọi `08006696` đọc GPIOB IDR | **Chỉ RAM**, không ghi EEPROM. Khi PB8=1: lần đầu lưu mode cũ vào `20000003` (`0800C34C`/`0800C350`), nếu mode ≠2 thì ghi 2 tại `0800C356`/`0800C358` và gọi `0800A0C0` tại `0800C35C`; đặt cờ `20000001=1` tại `0800C360`/`0800C362`. Khi PB8 thấp quá 500 tick (`0800C230` nạp `0x1F4`, so tại `0800C33A`): nếu cờ cũ=1, đọc mode hiện tại/lưu tại `0800C368`/`0800C36C`, nếu khác mode đã lưu thì ghi lại `0800C372` và gọi switch `0800C376`, xóa cờ |

Hệ quả: `G0+0=2` hiện tại **không đủ để nói mode 2 đã được lưu trong EEPROM**. Nó có thể là mode lưu từ trước (USB/USART1/phím), hoặc đang bị PB8 giữ ở mức cao và ép tạm sang 2 (đường PB8 không lưu EEPROM). Không thể phân biệt bằng riêng `09/02`; cần quan sát mode có đổi khi PB8/nguồn ngoài thay đổi hay không (không có opcode đọc trực tiếp PB8 đã chứng minh).

### 1.3 Tác dụng của mode 2 so với mode 4 trong `0800A0C0`

- `0800A0C0` nhận mode ở `r0`; đọc bản sao `G1+6` (`200019E6`) tại `0800A0C8`. Nếu `G1+6 == 1`: zero tạm tại `0800A0D0`, gửi `09/0/1` tại `0800A0D8` (serializer ép byte0 = 0), delay `0x32` tại `0800A0DC`/`0800A0DE`.
- `0800A0E2` lấy base GPIOB `40010C00`; `0800A0E4` nạp mask PB9 `0x0200`; `0800A0E8` so mode với 6; `0800A0EC` TBB với 6 nhánh:
  - mode 0 → `0800A0F6` clear PB9 (`080066A4`);
  - mode 1 → `0800A0FC` clear;
  - **mode 2 → `0800A102` SET PB9 (`080066A8`)**;
  - mode 3 → `0800A108` clear;
  - mode 4 → `0800A10E` clear;
  - mode 5 → `0800A114` clear;
  - mode ≥6 hoặc nhánh mặc định → `0800A11A` clear.
- Sau đó cả mọi mode đi chung: delay `0x0A` (`0800A11E`/`0800A120`), gửi `09/0/0` tại `0800A12A`, delay `0x32` tại `0800A12E`/`0800A130`, khôi phục `G1+6` tại `0800A134`, gửi `09/0/1` tại `0800A13C`, delay `0x32` tại `0800A140`/`0800A142`, rồi đặt bộ ba resend `200001E4=9`, `200001E5=0`, `200001E6=1` tại `0800A14A`/`0800A14E`/`0800A154`.
- So sánh trực tiếp mode 2 và 4:
  - **PB9:** mode 2 set, mode 4 clear — đây là khác biệt phần cứng duy nhất trong hàm switch.
  - **Gửi `09/r0`:** cả hai đều gửi; payload khác ở byte mode (`02` so với `04`). Không có thay đổi record output `04/r*`.
  - **Gửi `09/r1`:** cả hai đều gửi cùng chuỗi: lần đầu byte0 bị ép 0 do gate, lần sau byte0 thật (hiện 66) sau khi khôi phục gate. Không phụ thuộc mode.
  - **EEPROM:** bản thân `0800A0C0` chỉ ghi RAM `G1+6`, ghi RAM `200001E4..E6`, gửi USART2 và điều khiển PB9; **không gọi `08006B48`**. Việc lưu EEPROM `0x0390` nằm ở caller (USB/USART1/phím, bảng trên); startup/PB8 không lưu.
  - **USART2/peer:** cùng một luồng gửi global; mode chỉ khác byte trong `09/r0`; không có thay đổi cấu hình UART hay thanh ghi ngoại vi USART nào theo mode. `G0+2` peer status không bị chạm trong `0800A0C0`.
- Một nhánh phụ duy nhất thấy `G0+0` được dùng ngoài các chỗ trên: ISR `080063F8` (vector EXTI9_5) đọc mode tại `08006406`, so `>2` tại `08006408`, nếu đúng thì ghi `1` vào `20000024` tại `08006410`. Mode 4 thỏa `>2`, mode 2 không. Chưa truy được consumer âm thanh của `20000024`; không đủ căn cứ coi đây là khác biệt gây mất tiếng.

### 1.4 Mode 2 có phải Bluetooth/AUX không?

**Kết luận: chưa chứng minh được tên nguồn Bluetooth/AUX.** Bằng chứng firmware chỉ cho thấy:

- Mode là số 0…5 (TBB 6 nhánh); chỉ mode 2 set **một chân GPIO PB9**; PB8 mức cao cũng ép RAM mode=2 rồi gọi switch.
- Không có bất kỳ đoạn mã nào đổi UART theo mode: USART1 (`40013800`) và USART2 (`40004400`) vẫn là hai kênh cố định (USART1 điều khiển/display; USART2 peer DSP). Không có stack/chuỗi Bluetooth trong image đã đọc; mode không ghi thanh ghi USART hay chọn nguồn UART.
- Nếu phần cứng ngoài dùng PB9 (và có thể PB8 là chân chọn nguồn) để chọn AUX/Bluetooth hoặc enable module, thì firmware chỉ tác động qua **PB9** (set ở mode 2) và **PB8** (input ép mode 2), không qua UART. Cần sơ đồ mạch hoặc đo PB9/PB8 để gọi tên nguồn; không thể khẳng định AUX/BT chỉ từ firmware.

---

## 2. GPIO PB9

### 2.1 Cấu hình và thao tác set/clear

- Cấu hình GPIO chung lúc startup nằm trong `08008CC4`. Tại `08008D0A` đặt `r4=2`, `08008D10` đặt `r5=0x10`. Đoạn `08008DD8`–`08008DEA` tạo mask `0x0200` (PB9) bằng `lsls r0,r4,#8`, đóng gói struct tại `08008DDE`/`08008DE2`, lấy base GPIOB tại `08008DE8` và gọi `0800658C`.
- `0800658C` phân tích struct: `08006592` lấy byte3, `08006594` lấy nibble thấp, `08006598` kiểm bit4 (`lsls r4,#27`), `0800659A` nhánh bpl; với byte3=`0x10` bit4=1 nên `0800659C` lấy byte2=`2` và OR tại `0800659E`, cho nibble mode = 2. Trên GPIO STM32F1, nibble CRH `2` là **general-purpose output push-pull**, không phải alternate-function. Vậy PB9 là ngõ ra GPIO thường, không phải chân UART/nguồn xung clock.
- Hai helper thao tác pin:
  - `080066A4`: `str r1,[r0,#0x14]` → ghi **BRR** (reset/clear bit).
  - `080066A8`: `str r1,[r0,#0x10]` → ghi **BSRR** (set bit).
- Xref PB9 cụ thể trong toàn bộ firmware (chỉ có các chỗ sau):
  - Literal base GPIOB `0800A160` = `40010C00`; mask PB9 `0800A0E4` = `0x0200`.
  - Set: duy nhất `0800A102` gọi `080066A8` (nhánh mode 2).
  - Clear: `0800A0F6`, `0800A0FC`, `0800A108`, `0800A10E`, `0800A114`, `0800A11A` đều gọi `080066A4` (mode 0,1,3,4,5 và mặc định ≥6).
  - Không tìm thấy instruction nào khác dùng mask `0x200` với GPIOB; các call khác tới `080066A4`/`080066A8` trong startup/USB timeout dùng chân khác (PC14/PB4/PA6/PB5/PA8...), không phải PB9.
- Trong `0800A0C0`, gate toàn cục `G1+6` được zero tạm tại `0800A0D0` trước khi chọt PB9 và khôi phục tại `0800A134` sau khi đã gửi global; đây là bọc “tắt tiếng mềm” quanh thao tác chuyển nguồn, không phải PB9 tự làm mute.

### 2.2 Mục đích điện

- **Không phải tín hiệu reset peer:** đường reset/peer startup trong `08008CC4` dùng PC14 và PB4 (pulse low/high tại `08008EB0`/`08008EC2`, `08008ECA`/`08008ED8` khi timeout probe), không dùng PB9. PB9 giữ mức cao liên tục suốt mode 2, không phải xung.
- **Không phải cổng UART/AF:** đã cấu hình GPIO output push-pull, không có ngoại vi nào đọc/ghi PB9 ngoài `0800A0C0`.
- **Không phải gate mute mềm:** gate âm lượng/global là `G1+6` (`200019E6`) trên đường serializer USART2, độc lập PB9.
- Ứng viên hợp lý nhất: **chọn/enable đường nguồn vào ngoài, relay hoặc analog switch** (vì PB9 chỉ bật đúng một mode nguồn là mode 2, và PB8 có thể ép mode 2). Tuy nhiên không có sơ đồ/đo điện để phân biệt “chọn input”, “enable nguồn analog”, “relay mute” hay “enable module ngoài”. Không kết luận quá “control input 2/AUX” khi chưa có phần cứng.

---

## 3. G1 tại `200019E0` và mã hoá volume

### 3.1 Giá trị và ý nghĩa byte

- Snapshot hiện tại `G1 = 42 00 19 00 00 32 01 00`:
  - `G1+0..1` (word0 LE) = `0x0042` = **66**.
  - `G1+2` = `0x19` = **25**; `G1+3=0`; `G1+4=0`; `G1+5` = `0x32` = **50**; `G1+6` = **1** (gate); `G1+7=0`.
- Factory default `08006C48`–`08006C5C`: word0 = 60, +2=25, +3=0, +4=0, +5=50, +6=1. Như vậy **chỉ word0 khác default (66 thay vì 60)**; các byte còn lại trùng default. Startup đọc 24 B EEPROM `0x0390` vào `G0/G1/G2` tại `08006E76`–`08006E7E`, sau đó ép `G1+6=1` tại `08006F5C`.
- Word0 hiện tại 66 đúng bằng **trần của nhánh tăng** (xem 3.2), nên nhiều khả năng đang ở mức tối đa của tham số này.

### 3.2 Consumer: USB, USART1, USART2, EEPROM

| Đường | Địa chỉ | Hành vi với G1 |
|---|---|---|
| USB đọc `A2/09/05` | `080085A4` đọc 8 byte từ `200019E0` | Trả raw, không ép zero theo gate, không scale |
| USB ghi `A1/09/05` | `0800A636`–`0800A642` copy 8 B payload vào `G1`; `0800A652` gửi `09/0/1`; `0800A658`–`0800A65E` lưu 8 B EEPROM `0x0398`; `0800A662`–`0800A66E` đặt resend `9/0/1` | Không clamp, không scale; byte payload ghi thẳng cả word0 và +6 |
| USART1 đọc/response | `0800AFC0`–`0800AFC4` gửi byte thấp word0; `0800AFCA`–`0800AFD0` gửi byte cao; `0800B1BC` đọc `ldrh` word0 | Trả raw cho panel |
| USART1 đặt trực tiếp | `0800B1C0` lấy byte lệnh vào `r0`; `0800B2B8` `strh r0,[r5,#8]` ghi word0; gửi `09/0/1` tại `0800B2C0`; lưu `0x0398` tại `0800B2CA`–`0800B2D0`; resend | Nguồn byte 0..255, **không clamp** trong nhánh này |
| USART1 tăng | `0800B4E4` `cmp r1,#0x42`; `0800B4E6` bcs bỏ qua; `0800B4E8` add 1; `0800B4EA` ghi word0; gửi/lưu `0x0398` tại `0800B4F2`–`0800B4FE` | **Clamp max 66 (`0x42`)** |
| USART1 giảm | `0800B570` `cbz r1` bỏ qua; `0800B572` sub 1; `0800B574` ghi word0; gửi/lưu `0x0398` tại `0800B57C`–`0800B588` | **Clamp min 0** |
| USART2 serializer `09/r1` | `0800999C`–`080099A0` đọc byte `G1+r5`; `080099A6` đọc `G1+6`; `080099AA` nếu gate=0; `080099AC` chỉ khi `r5==0`; `080099AE` ép byte0 = 0; gửi raw tại `080099BA`/`080099C0` | **Không scale, không clamp**; chỉ ép byte0=0 khi `G1+6=0`. Byte `+6=0` vẫn nằm trong payload |
| EEPROM load | `08006E76`–`08006E7E` đọc `0x0390`; `08006F5C` ép `G1+6=1` | Word0 load raw; gate bị override lên 1 |

Clamp tổng hợp:
- Nhánh tăng USART1: **0…66** (`0x42`), hiện tại 66 = trần.
- Nhánh giảm USART1: **0…** (không âm).
- Nhánh đặt trực tiếp USART1: byte 0…255, không clamp.
- USB `A1/09/05`: 8 byte raw, word0 0…65535, không clamp.
- Serializer: raw, trừ byte0 bị ép 0 khi gate=0.
- Không có clamp nào biến 66 thành 660 trong MCU.

### 3.3 So với template `0800C58E` / `0800C6B6` và nhánh ×10 của r31+2

- Template flash cho block 04/0 bắt đầu `0800C58E`, block 04/1 bắt đầu `0800C6B6`. Tại `+0xF8` của mỗi block:
  - `r31+2` ở `0800C688` (block0) và `0800C7B0` (block1) đều là `58 02` = **0x0258 = 600**.
  - `r31+0 = 1`, `r31+6 = 0`, `r31+7 = 6` ở template.
- Nhánh USART1 đặt mức output trực tiếp nằm riêng ở `0800AC60`: `0800AC74` lấy byte lệnh, `0800AC7A`–`0800AC82` nhân ×10 (dạng `r0 + 4*r0` rồi `lsl #1` = ×10), `0800AC86` ghi `strh [block+0xFA]` tức **r31+2**, rồi `0800AC90` gọi serializer cho `04/block/31`. Nhánh cặp output 4/5 tại `0800B334`–`0800B346` cũng ghi trực tiếp word vào VA `20001340`/`20001468` = r31+2 của block 4/5.
- Helper tăng/giảm r31+2: `0800AB7A` đọc `[r2,#0xFA]`; `0800AB88` ghi lại; giới hạn tăng <600 được kiểm trước; `0800AC2E` giảm nếu khác 0. Do đó r31+2 có dải “chuẩn” 0…600 qua phím, nhưng nhánh đặt trực tiếp ×10 từ byte 0…255 có thể tới 2550 và không bị clamp 600 tại chính nhánh đó.
- **Không có instruction nào đọc G1 word0 rồi ghi vào r31+2.** Hai đường độc lập: G1 word0 là tham số global (`09/r1`), r31+2 là tham số theo block (`04/r31`). Nếu G1 word0=66 được map ×10 trực tiếp thì r31+2 sẽ là 660, nhưng code không làm vậy; giá trị quan sát là 600 (block4 hiện tại, và cả 10 block ở export cũ). Sự trùng `default 60` với `template 600` chỉ là mốc thiết kế, không phải bằng chứng có phép nhân trong MCU.

### 3.4 Kết luận về bản chất G1 word0

- **Chắc chắn (cao):** G1 word0 là một scalar global 16-bit, mặc định 60, được chỉnh bởi đường USART1 (đặt trực tiếp byte hoặc +/- có trần 66/sàn 0), ghi bởi USB `A1/09/05`, lưu EEPROM `0x0398`, gửi peer trong `09/r1` byte0; MCU không áp nó vào r31+2 hay record output nào.
- **Ứng viên (vừa):** đây là **master volume / global level** (hoặc giới hạn/scale master) phía peer/panel, vì nó là scalar global duy nhất có núm +/- và đang ở đúng trần 66. Không thể gọi là **input gain** theo từng input: không có đường nào nối G1 tới bank 03/record input, không có bảng nào theo input. Không thể chứng minh đơn vị dB hay nghĩa “master” nếu chỉ có firmware MCU; peer mới diễn giải byte này.
- Nếu đây là master volume, việc nó tăng 60→66 (trần) sẽ tác động toàn cục, không tự giải thích việc chỉ còn H3 phát; nó chỉ là thay đổi cấu hình cần ghi nhận, không phải bằng chứng nhân quả.

---

## 4. Gate toàn cục `G1+6` tại `200019E6`

### 4.1 Quy tắc serializer và mọi nơi ghi gate

- Trong `080098EC`, nhánh group 09 tại `0800999C`: `r0 = G0_base + 8*r` (với r=1 là `200019E0`), `080099A0` đọc byte thứ `r5`; `080099A2`–`080099AC` chỉ với `r=1` và `r5=0`: nếu `G1+6 == 0` thì `080099AE` đặt `r7=0`. Các byte khác (kể cả `G1+6` ở offset 6) vẫn được phát nguyên; byte0 chỉ bị ép 0 **trên đường USART2**, RAM `G1+0` không bị xóa (`0800A0D0` chỉ ghi gate, không ghi word0).
- Các instruction ghi `200019E6` trong toàn bộ listing:
  - `08006C5C`: factory default = 1.
  - `08006F5C`: startup sau load = **1** (luôn ép, kể cả EEPROM từng là 0).
  - `0800A0D0`: zero tạm trong switch mode; `0800A0C8`/`0800A0CC` chỉ chạy nhánh này nếu gate trước đó đúng bằng 1; khôi phục tại `0800A134`.
  - `080089F6`: zero tạm trong bulk; đọc giá trị cũ tại `080089F0`; khôi phục tại `08008A3E`.
  - `0800B804`: zero tạm trong nhánh USART1 resend global; đọc cũ tại `0800B800`; khôi phục tại `0800B890`.
  - USB `A1/09/05` copy 8 byte payload vào G1 tại `0800A636`–`0800A642`, nên có thể ghi +6=0 (và lưu EEPROM `0x0398`) nếu payload như vậy; không phải đường nội bộ tự phát.
- Không có consumer nào khác đọc/ghi `200019E6`; peer RX `08009C30` không chạm G1.

### 4.2 Thời lượng gate=0 và khôi phục

- `0800614E` là delay vòng lặp mềm: `0800614E` nạp `r2=0x2710` (10000), vòng `08006156`–`0800615C` lặp 10000 lần cho mỗi đơn vị `r0`, ngoài cùng `0800615E`–`08006164` giảm `r0`. Không có chuyển đổi ms trong code; chỉ nên nói “đơn vị delay phần mềm”, không khẳng định ms tuyệt đối.
- Mode switch `0800A0C0`: gate 0 từ `0800A0D0` đến `0800A134`. Trong khoảng đó có delay 50 (`0800A0DC`), chọn PB9, delay 10 (`0800A120`), gửi `09/0/0`, delay 50 (`0800A12E`); khôi phục trước `0800A13C` và delay 50 sau. Gate không tồn tại qua lời gọi hàm; trở lại 1 ngay trong cùng hàm nếu trước đó là 1.
- Bulk `080089E0`: gate 0 từ `080089F6` đến `08008A3E`; gồm `09/0/1`, delay 5 (`08008A06`), `09/0/0`, delay 5 (`08008A16`), rồi vòng 10×36 record `04` (`08008A1C`–`08008A3C`, mỗi record delay 10 tại `08008A2A`), khôi phục gate; sau đó gửi lại `09/0/1` (`08008A46`) và delay 10 (`08008A4C`). Thời gian dài hơn nhiều so với switch; đây là gate của cả đợt bulk (startup sau peer-ready, hoặc load preset tại `08007370`).
- USART1 resend global `0800B7FE`–`0800B89E`: ghi `G0+3` tại `0800B7FE`, đọc gate cũ `0800B800`, zero `0800B804`, gửi `09/0/1` `0800B80C`, delay 10 `0800B812`, lưu G0 EEPROM `0x0390` `0800B81E`, gửi `09/0/0` `0800B828`, delay 10 `0800B82E`, trả lời panel rồi khôi phục `0800B890` và gửi lại `09/0/1` `0800B89E`. Gate trở lại trong cùng handler.
- Startup: restore load xong ép gate=1 tại `08006F5C`; bulk sau đó tạm 0/khôi phục; kết quả cuối RAM là 1. Không có timer hay trạng thái “chờ peer” nào giữ gate=0.

### 4.3 “Mute toàn cục tạm thời” hay “đang chờ peer”?

- **Kết luận (cao cho hành vi mã):** đây là **gate toàn cục tạm thời trên payload `09/r1`** dùng trong lúc chuyển mode/đẩy global/bulk/apply preset, không phải cờ chờ peer. Nó luôn được khôi phục trong cùng hàm; startup luôn ép 1; peer status chỉ tác động `G0+2` bit1, không tác động `G1+6`.
- Nếu diễn giải âm học, đây là ứng viên mạnh cho “temporarily mute/zero master trong lúc cập nhật tham số để tránh glitch”; nhưng MCU chỉ bảo đảm byte0 của `09/r1` bị 0 hoá khi gate=0. Không có bằng chứng peer thực sự cắt tiếng theo byte này, và không nên gọi là trạng thái “đang chờ peer”.
- Điều làm gate=0: (1) switch mode khi gate trước =1; (2) bulk startup/preset; (3) nhánh USART1 resend global; (4) USB `A1/09/05` ghi payload có byte6=0 (có thể tồn tại tới reboot, nhưng startup ép lại 1). Không có peer timeout đơn thuần làm gate=0.

---

## 5. Cờ theo output `r31+0` và `r31+6` — phát hiện lỗi backup-live

### 5.1 Chứng minh snapshot hiện tại đọc lặp block 4

- Mapping frame request từ `080097E0`–`080097EE`: byte6→`r0` (slot), byte7→`r1` (group), byte8→`r2` (index), byte9→`r3` (selector); `0800980E` gọi `0800802C`. Trong `0800802C`, `08008032` đặt `r4 = r2` (index). Nhánh group 04 `080081E8` dùng `r4` làm block index (nhân stride 0x128 tại `080081EC`/`080081F6`); selector `0x77` được kiểm tại `080081FC`/`080081FE` và đi nhánh RAM `0800822A`.
- `backup_live.py` dùng `build_frame(0xA2, 0x01, grp, opcode, 0x77, bytes([blk]))`, tức byte7=`grp`, **byte8=`opcode` cố định = 0x03 hoặc 0x04**, không phải `blk`. Vì vậy mọi request group 04 đọc index 4; mọi request group 03 đọc index 3.
- Kiểm chứng từ manifest hiện tại: cả 10 response group 04 đều có header echo index **4**, selector **119 (`0x77`)**, length 296; cả 10 payload hash giống nhau (`4346213e0bd47f14…` rút gọn; cùng một block); payload giống hệt block 4 của `export-01` (và r31 `01 00 58 02 00 00 00 06`). Group 03 cả 5 response đều echo index **3**, payload toàn 00.
- Hệ quả: dữ liệu “r31+0=1 cho 10 output / r31+6=0 cho 10 output” hiện tại là **ảo giác của lần đọc lặp block 4**; không thể dùng để so sánh 10 output. Chỉ block 4 hiện tại được xác nhận; 9 block còn lại chưa có snapshot đúng.

### 5.2 Dữ liệu export-01 cũ (đọc đúng 10 block)

Từ `python-zac009/export-01` (10 block khác nhau, manifest hợp lệ), r31 mỗi block:

| Logic block | r31+0 | r31+2 | r31+6 | r31+7 |
|---|---|---|---|---|
| 0 | 0 | 600 | 1 | 6 |
| 1 | 0 | 600 | 0 | 6 |
| 2 | 1 | 600 | 0 | 6 |
| 3 | 0 | 600 | 0 | 6 |
| 4 | 1 | 600 | 0 | 6 |
| 5 | 0 | 600 | 0 | 6 |
| 6 | 1 | 600 | 0 | 6 |
| 7 | 1 | 600 | 0 | 6 |
| 8 | 1 | 600 | 0 | 6 |
| 9 | 0 | 600 | 0 | 6 |

- `r31+0 = 1` ở các logic 2,4,6,7,8 (5 output); `r31+6 = 1` chỉ logic 0; `r31+2 = 600` cả 10; `r31+7 = 6` cả 10.
- Việc 5 vị trí `r31+0=1` trùng số lượng 5 output từng phát (H2/H3/H4/H6/H10) là một **trùng hợp đáng chú ý**, nhưng không có bằng chứng mapping logic→nhãn H, không có consumer trong MCU kiểm byte này, và dữ liệu hiện tại không đủ 10 block để xác nhận nó thay đổi theo triệu chứng. Không kết luận đây là cờ enable/mute.

### 5.3 Consumer thực tế của r31+0/+6

- `0800A3F4`–`0800A410` copy nguyên 8 byte record 04 (không test bit), sau đó kiểm `r7 != 0x24` tại `0800A412`/`0800A414` trước khi cho phép phát lại; đây là giới hạn record index ở caller, không phải mute.
- `08009986`–`0800999A` là serializer group 04 chung: đọc 8 byte `+0..+7` và gửi nguyên thứ tự qua USART2; `08009998` `ldrb r7,[r0,r5]`; không có nhánh rẽ theo dữ liệu.
- Các xref trực tiếp duy nhất tới `r31+2` là các nhánh điều chỉnh mức (`0800AB7A`, `0800AB88`, `0800AC2E`, `0800AC86`, `0800ADAC`), không có xref cố định nào tới `r31+0` hoặc `r31+6` ngoài vòng copy/gửi chung. Không có instruction nào `tst/cmp` trên `r31+0` hay `r31+6` trong toàn listing.
- Kết luận: **`r31+0` và `r31+6` là byte dữ liệu opaque được MCU chuyển nguyên cho peer**, chưa chứng minh là mute/enable/phase/flag. Có thể peer dùng chúng, nhưng firmware MCU không áp dụng chúng thành mute/solo. `r31+2` là ứng viên mức/level theo output (có ×10 và clamp 600 ở đường phím), không phải master G1 và không bị G1 ghi đè trực tiếp.

---

## 6. Cờ peer `G0+2`, ready marker và bảng `09/40`

### 6.1 `G0+2 = 3`: bit nào từ đâu

- Bit0 (`0x01`) là mặc định sau boot: tại `08006E82` đọc PA15 bằng `08006696` mask `0x8000`; nhánh PA15=0 nhảy `08006F6C`, nhánh PA15≠0 ghi tại `08006E90` — **cả hai nhánh đều đặt `r6=1` rồi ghi `G0+2=1`**. Không phụ thuộc PA15. Đây là khởi tạo, không phải thông tin peer.
- Bit1 (`0x02`) là trạng thái peer động: ISR USART2 `08009C30` nhận frame bắt đầu bằng 3 byte `7F` (kiểm `08009CAE`–`08009CBC`), đủ 17 byte (`08009C66`), copy 3 byte trạng thái (`08009C6A`–`08009C78`), so với byte trạng thái trước (`08009C78`–`08009C7C`). Nếu `status & 0x30` khác 0 (`08009C82` `tst r0,#0x30`), OR bit1 vào `G0+2` tại `08009C8A`–`08009C90`; nếu không, clear bit1 tại `08009C94`–`08009C9A`.
- Vì vậy `G0+2=3` = bit0 boot (1) + bit1 đã từng thấy status peer có `0x30` (1). Nó **không chứng minh peer ready** và có thể trở về 1 nếu status peer mới không có `0x30`.
- Ready marker `5A`: trong cùng handler, `08009CA0` so byte trạng thái thứ ba với `0x5A`; nếu đúng, `08009CA4` set `200001BF=1` và `08009CA6` set `200001C0=1`. Startup xóa `200001C0` tại `08008E92`, gửi probe `04/0/31` tại `08008E94`, rồi chờ `200001C0` tại `08008F0C`; nếu timeout thì pulse PC14/PB4 và retry, quá 5 lần thì reset (`08008EE4`–`08008F0A`). Do đó nếu thiết bị đã vào main loop bình thường thì marker `5A` đã từng được nhận lúc boot; nhưng `G0+2` bit1 hiện tại không phải cờ ready đó.
- Không có consumer nào đọc `G0+2` bit1 ngoài chính handler ghi nó (theo listing); nó là trạng thái chẩn đoán/transport.

### 6.2 Bảng `09/40` 50 byte toàn 0

- Snapshot hiện tại `09/40` trả 50 byte toàn `00`. Firmware: startup đọc 50 B EEPROM `0x0355` vào `200019A6` tại `08006E0E`/`08006E14`; USB đọc trả 50 B tại `0800877A`; USB `A1/09/40` copy 50 B payload vào `200019A6` tại `0800A962`–`0800A970`, lưu EEPROM `0x0355` tại `0800A9AE`–`0800A9B4`, rồi vòng `r4=0..5` gửi `04/r4/31` tại `0800A97E`–`0800A9AA` (biến thể header `200001C1` tại `0800A9D4`).
- **Không có instruction nào đọc/kiểm/giảm 50 byte này sau khi load.** Nó là bảng opaque: MCU không dùng nó làm hàng đợi resend/pending. Vì vậy nhận định “50 byte toàn 0 ⇒ không output nào đang chờ peer xác nhận” **không được firmware chứng minh**; chỉ có thể nói bảng đang toàn 0. Nếu công cụ/peer ngoài dùng bảng này, cần tài liệu phía peer; không suy từ mã MCU.

---

## 7. Liên hệ với triệu chứng H3 và các giả thuyết

Các khác biệt đã xác nhận so với factory ở snapshot hiện tại:

1. `G0+0 = 2` thay vì 4: mode nguồn khác default; chỉ mode 2 bật PB9; có thể là mode được lưu hoặc PB8 đang ép tạm.
2. `G1 word0 = 66` (trần nhánh tăng) thay vì 60: scalar global tăng tới max; không được MCU áp vào r31+2; nhiều khả năng là master volume phía peer nhưng không đủ chứng minh.
3. `G0+2 = 3`: bình thường về cơ chế (bit0 boot + bit1 peer status), không phải lỗi.
4. `G2` và các byte G1 khác trùng factory; `09/40` toàn 0.
5. Dữ liệu r31 hiện tại **chỉ có block 4** hợp lệ (lặp 10 lần do lỗi script); không thể nói gì về 10 output hiện tại từ backup-live.

Giả thuyết theo thứ tự hợp lý:

- **A. Mode 2/PB9 đang chọn một đường nguồn ngoài chỉ còn một channel (hoặc module nguồn ngoài chỉ phát một kênh tới đường H3).** Đây là thay đổi trạng thái cụ thể nhất gắn với nguồn/phần cứng; PB9 chỉ bật ở mode 2, PB8 có thể ép mode 2. Cần sơ đồ/đo PB9 hoặc thử quan sát read-only khi mode đổi tự nhiên (không ghi lệnh).
- **B. Peer/DSP hoặc đường analog sau DSP chỉ còn H3.** Không loại trừ được bằng MCU: firmware không có mute/solo per-output đã chứng minh; r31+0/+6 chỉ là byte gửi peer. Cần capture/đo tín hiệu H2/H3 cùng lúc hoặc soul peer.
- **C. G1 master ở 66 gây lỗi/giới hạn phía peer.** Ít khả năng giải thích “chỉ một output” nếu master là toàn cục, nhưng vẫn cần peer hiểu byte này.
- **D. Cấu hình per-output hiện tại khác export cũ.** Chưa thể kiểm vì backup-live đọc lặp block 4; phải đọc lại đúng 10 block (mục 5 và `diagnostic_protocol.md`).

Quy trình read-only reversible, không dùng A1, không gửi lệnh thay đổi trạng thái, nằm tại `h3-diagnosis/diagnostic_protocol.md`.

---

## 8. Tái lập kiểm chứng

Từ work root:

```text
python3 h3-diagnosis/validate.py
```

Script chỉ stdlib, chỉ đọc file local; kiểm hash firmware/listing/snapshot, giá trị global, lỗi lặp block 4 của backup-live, đối chiếu export-01, các TBB/literal/instruction trọng yếu và kiểm mọi địa chỉ firmware được dẫn trong báo cáo/evidence có tồn tại trong listing hoặc vùng dữ liệu flash đã cho phép. Không mô phỏng peer, không gửi lệnh, không thay thế kiểm chứng phần cứng.
