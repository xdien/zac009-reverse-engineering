# ZAC-009 — báo cáo firmware tĩnh cho sửa chữa và tương thích

## Các cổng xác minh

| Cổng | Kết quả |
|---|---|
| G1 — USB descriptors và callback | Đạt tĩnh trên boot và app. `0483:5750`, interrupt OUT `0x01` / IN `0x82`. Hướng được kiểm từ cả bit CTR của EPnR, bảng callback tái dựng, lẫn các hàm đọc/ghi PMA. |
| G2 — khung host | Đạt tĩnh. `77 77 77 EE`, XOR 8 bit, `AA`; loại CHS/PXE và `5A…` khỏi sync HID dài. |
| G3 — thăm dò và version | Đạt tĩnh cho nhánh `A2/09/CC` và `A2/09/04`; không chứng minh trình tự phiên của host. |
| G4 — ZIP/map/reset | Đạt tĩnh. Đối chiếu byte với dump và replay scatter; không xác nhận silicon hoặc kích thước bộ nhớ vật lý ngoài chỉ báo file. |
| G5 — audio và ngoại vi | Một phần: dispatch, khối tham số, cấu hình nguồn, lưu preset và đường USART2 có bằng chứng. Không đủ bằng chứng để gọi các record theo chức năng âm thanh cụ thể. |
| G6 — đối chiếu thiết bị thật | Không chạy, ngoài phạm vi. Không có traffic, USB probe, timing, EEPROM runtime, đo tín hiệu, hoặc lệnh hiện trường. |

## Tính toàn vẹn đầu vào

ZIP `doc_5d553a19d7e3_flash_zac-009-fw.zip`: SHA-256 `55dd8f8bf321943326458d10e70773f2d6e8f831b53cda1adaf099b735112803`.

| Member | Byte | SHA-256 |
|---|---:|---|
| `flash_64k.bin` | 65536 | `97a5085c2266c5662e2079731440930fd150f8213fad218578b5ded06b4b2386` |
| `flash_128k.bin` | 131072 | `d74a1cfafbd9ccf6fb38cdbb0fa8c17d76d0e812dc62b9c2a66cbc0ecb3021f4` |
| `flash_size.bin` | 2 | `eec4121f2a07b61aba16414812aa9afc39ab0a136360a5ace2240dc19b0464eb` |
| `option_bytes.bin` | 16 | `c0b942fbb9fe967ec0e7b675e080d48c930fc5fe3fde70f6dd6f9646fdffc0d3` |

Không sai khác trong 65536 byte chung; nửa trên dump 128 KiB có 65536 byte `FF`. Không xem hai file là hai firmware khác nhau. Xem `memory_map.md` cho giới hạn vùng, vector, reset và địa chỉ thiết bị ngoại vi.

Chuỗi có xref: version app `0x08008000` (`0x080085EE`); boot `0x08003DFC` (`0x08001C1C`, khác payload thật theo dự đoán); descriptor `Audio_Equipment` được trỏ từ SRAM init. `DSP Audio` (`0x08008015`), `DSP Processer` (`0x0800D446`, nguyên văn) là nhãn/chuỗi, không phải model chip. Các AT string từ `0x08008978` đi cùng `0x080087FC`, không chứng minh hãng hay nội dung DSP. Full scan ứng viên ASCII/UTF-16LE (gồm các lần tình cờ trùng dữ liệu): `evidence/strings.tsv`.

## Audio: những gì đã nối được từ HID xuống thiết bị

`0x080097A4` nhận khung hợp lệ → `A1` tại `0x0800981C` gọi `0x0800A1A0`; `A2` tại `0x0800980E` gọi `0x0800802C`. Nhóm `03` có stride khối `0x120`, `04` stride `0x128`, record 8 byte. Dấu hiệu: chuỗi so sánh/copy `verified-run/evidence/decompiled/0800a1a0.c` dòng 74–218 và `0800802c.c` dòng 45–282 (đường dẫn từ work root). Nhánh query `A2` với selector `77` ở byte 9 đi qua đường đọc (`0x08008092`, `0x080081FC`); nhánh A2 khác có thể apply và ghi EEPROM. Không gộp mọi A2 vào "chỉ đọc".

```text
# Tóm lược A1/04, slot hiện hành; từ 0800a1a0.c và listing
record_address = output_bank + block_index * 0x128 + record_index * 8
copy_payload_into_bank()
# Với record live thông thường, 0x0800A46C gọi serializer.
# Khi ghi nhiều record, loop tại 0x0800A430 gửi lại các record cấu hình.
serialize_group04_to_usart2(); reply_hid_51()
```

`0x080089E0` gửi vòng 10 block đầu ra × 36 record (`0x08008A24`), có gửi thêm global trước/sau. Không suy từ 10 block ra số cổng vật lý hoặc từ giới hạn chỉ số của một nhánh ra dung lượng thật. `0x0800A1A0` cũng gọi `0x080098EC` với group `03`, nhưng `0x08009904–0x08009906` loại group `03` khỏi đường phát `5A` trong serializer đó. Chưa nối được group `03` với khâu xử lý cuối. Preset bảng EEPROM dùng công thức `0x400+slot*0x1120` (`0x080073F8`); `0x08007370` chọn/nạp lại slot. Khi apply, không coi EEPROM chỉ là cache không tác dụng.

| Hạng mục | Kết quả / độ tin cậy |
|---|---|
| Routing / chọn nguồn | Ứng viên có chứng cứ mức vừa: `A1/09/02` cập nhật 8 B ở `0x200019D8`, EEPROM `0x390`, gọi `0x0800A0C0` tại `0x0800A616` khi mode đổi. Mode 2 ghi set GPIO PB9 (`0x0800A102`); các mode case khác ghi clear; có đẩy lại group `09` qua UART. Chưa biết tên connector và ma trận mix. |
| Mute | Ứng viên gating, mức thấp: `0x080089E0` lưu/zero/khôi phục byte global `+0x0E` quanh một đợt apply; `0x080098EC` dùng giá trị này để điều kiện hóa byte đầu của record global 1. Chưa chứng minh đó là mute, reset hay cơ chế giữ trạng thái khác; không gán polarity cho lệnh host. |
| Volume và gain | `09/05`, `09/06` vận chuyển bank 8 byte, `04` chuyển record đầu ra. Chưa có đối chứng để gán byte volume/gain, dB, phạm vi hoặc scaling. |
| EQ, crossover và delay | Chỉ xác định transport/stride/khối tham số. Không có bằng chứng đủ để gán ID band, tần số, Q, slope, hệ số hoặc đơn vị delay từ dump MCU. Không coi các hàm chờ như `0x0800614E` là audio delay. |

## Ngoại vi: đã chứng minh đến đâu

- **USART2 — cao cho đường truyền, chưa xác định chip nhận.** `0x080098EC → 0x08009A4C → 0x08009E64` ghi USART2 (`0x40004400`, thanh ghi dữ liệu `+4`), phát `5A 5A 5A EE` kèm các record `04/09`. `0x08009C30` là đường RX riêng. `0x08008CC4` probe bằng record `04/0/1F` khi khởi tạo và chờ trạng thái trước khi bulk apply; không gọi record đó là volume/mute. Path phù hợp với peer xử lý tham số audio; không chứng minh UART nối thẳng chip DSP hay tới MCU trung gian, và không chứng minh đường dữ liệu audio.
- **USART1/3 — cao cho MMIO/IRQ.** `0x08009AB8` khởi tạo 3 USART, IRQ app `0x08009C04`/`0x08009CD8` đưa source 2/6 vào parser chung. AT workflow `0x080087FC` là thêm bằng chứng về điều khiển ngoại vi, không đủ để gán model hoặc chân đầu nối.
- **I2C mềm — cao cho bus lưu cấu hình.** `0x08006AA4` START trên GPIOB, PB6 SCL/PB7 SDA theo bit loop `0x08006A68`; `0x080067E0` gửi `A0`, địa chỉ word hai byte; `0x080069A0` repeated START rồi `A1`; địa chỉ 7-bit `0x50`. `0x08006B48` tách trang 64 byte. Cách dùng cho settings/preset phù hợp EEPROM, không phải bằng chứng bus tới DSP. Chưa chốt part number.
- **GPIO — cao cho thao tác, vừa cho chức năng.** PB9 source-select nêu trên; `0x08008CC4` thao tác GPIO trong trình tự khởi tạo ngoại vi, chưa gán pin reset/mute phần cứng nếu thiếu sơ đồ.
- **SPI / I2C controller — chưa xác lập đường DSP.** Scan literal word-aligned cho base SPI1/SPI2 và I2C1/I2C2 kiểu STM32F1 không có hit (`evidence/facts.json`); không loại trừ base được tổng hợp bằng instruction, bit-bang hoặc xử lý ở peer. Không kết luận "không có SPI".

## Tái lập và giới hạn

Từ work root, Python 3 stdlib; không cần Ghidra chạy lại, không cần cài gói. Thay `/path/to/original.zip` bằng đường dẫn ZIP gốc. Output mới phải chưa tồn tại và nên nằm trong `security-deliverables/` để không sửa bằng chứng trước đó.

    python3 security-deliverables/analyze.py /path/to/original.zip . security-deliverables/replay
    python3 security-deliverables/verify.py security-deliverables . security-deliverables/replay

`analyze.py` kiểm lại ZIP, Thumb anchors/branches và literal, vectors, scatter, USB/HID; tính fixtures và đối chiếu với `verified-run/`. `verify.py` kiểm liên kết CSV/JSON với listing, kiểm lại các trường wire và tính tái lập byte-for-byte từ lần chạy thứ hai. `function_map.csv` là bảng chọn lọc đường bình thường; `ghidra_entry` tra `../verified-run/evidence/decompiled/<entry>.c` nếu có, hoặc theo listing. Một số địa chỉ là nhánh/tail trong hàm Ghidra lớn, không phải function boundary độc lập. Pseudocode chỉ là diễn giải; khi lệch thanh ghi/đối số hoặc indirect branch, ưu tiên listing và byte gốc.

Để chốt G5/G6 cần dữ liệu có sẵn từ phía chủ thiết bị, chẳng hạn capture HID bình thường cho từng thay đổi UI riêng lẻ và ảnh PCB/sơ đồ hoặc tài liệu peer. Không thực hiện thu thêm dữ liệu từ thiết bị trong lần này.
