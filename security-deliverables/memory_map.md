# ZAC-009 — bộ nhớ và khởi động

Nguồn: ZIP gốc, kiểm tra byte/literal/vector trong `evidence/facts.json`; địa chỉ MMIO đặt tên theo layout tương thích STM32F1, không phải kết luận model MCU. Các khoảng dưới đây bao gồm cả hai đầu nếu không ghi khác.

| VA | Quan sát tĩnh |
|---|---|
| `0x08000000–0x08003F2F` | Boot: vector, code, descriptor/data và stream khởi tạo. `3F2F` là byte cuối khác `FF` trong vùng boot, không đồng nghĩa cuối code. |
| `0x08003F30–0x08004BFF` | Padding `FF`. |
| `0x08004C00–0x08004FFF` | Trang xen giữa, chỉ 20 byte khác `FF`; chưa gán cấu trúc hay chức năng. Không coi là phần executable. |
| `0x08005000–0x0800D473` | App: vector, code, literal/data, descriptor, mẫu mặc định và scatter. `D473` là byte cuối khác `FF` trong toàn dump. |
| `0x0800D474–0x0800FFFF` | `FF` tới cuối vùng 64 KiB trong cả hai dump. |
| `0x08010000–0x0801FFFF` | Toàn `FF` trong riêng dump 128 KiB. Đây là dữ liệu trả về trong file, không chứng minh có 128 KiB flash vật lý. `flash_size.bin = 40 00` LE → 64 KiB. |

## Vectors và reset

- Boot `0x08000000`: MSP `0x20001088`; raw reset `0x08000121`, entry `0x08000120`. Gọi clock/system init `0x080025DC`; `0x08002618` ghi VTOR base boot. CRT `0x080000EC` → scatter → `0x08003BEC`. Bình thường có đường bàn giao ứng dụng tại `0x08001410`, dùng bảng vector `0x08005000` (literal `0x08001468`, `BX` tại `0x08001464`).
- App `0x08005000`: MSP `0x20001E10`; raw reset `0x08005101`, entry `0x08005100`. System init `0x08009508`, CRT `0x080050EC`, scatter `0x0800569C`, main `0x0800C1EC` đặt VTOR qua `0x08007A44` (`0xE000ED08`) rồi xử lý normal HID. Hai vector đều trỏ Thumb; `evidence/facts.json` có 59 word/bảng, không coi mọi vector là handler riêng. Slot 36: boot `0x08002E81`, app `0x08007FFD`; app 53/54/55: `0x08009C05/0x08009C31/0x08009CD9`.
- SRAM bắt đầu `0x20000000`. Boot scatter table `0x08003DD8`: giải nén nguồn `0x08003E64` tới `0x20000000` (576 B); row `0x08003DE8` zero 3656 B từ `0x20000240`. App table `0x0800D360`: nguồn `0x0800D380` tới `0x20000000` (704 B); row `0x0800D370` zero 6992 B từ `0x200002C0`. Hai kết quả byte-for-byte khớp ảnh init SRAM cũ. Buffer mô hình 20 KiB của script không phải đo kích thước SRAM.

| Địa chỉ | Xref / chức năng đã truy |
|---|---|
| `0x20000162`, `0x20000227` | App: flag frame-ready (`0x080097AA`) và địa chỉ logic (`0x08007E52`). |
| `0x200002F9`, `0x2000033A` | App: buffer report OUT (`0x0800619E`) và padding IN (`0x080061CE`). |
| `0x200003F2`, `0x20000592` | App: vùng khung RX và TX (`0x080097BE`; TX literal `0x080098E4`). |
| `0x20000806`, `0x20000DA6`, `0x200019D8` | App: khối tham số group `03`, `04`, và cấu hình chung; literal tại `0x08008438/0x08008450`, xref `0x0800A602`. |
| `0x40005C00`, `0x40005C44`, `0x40006000` | USB EP registers, ISTR, PMA; `0x08009F04` và `0x08007BA0/0x0800A174`. PMA offset logic khác VA tuyến tính. |
| `0x40021000`, `0xE000ED08` | RCC và SCB VTOR; `0x080025E6`, `0x08007A4C`. |
| `0x40013800`, `0x40004400`, `0x40004800` | USART1/2/3 (literals `0x08009BF8/BFC/C00`); xem firmware_report.md cho đích và giới hạn. |
| `0x40010C00` | GPIOB, I2C mềm trên PB6/PB7, PB9 chọn chế độ (`0x08006AA4`, `0x0800A0C0`). |
| `0x1FFFF7E8` và lân cận | Đọc định danh hệ thống trong boot/app (`0x08001392`, `0x08006704`). Không có giá trị do phần cứng cung cấp trong ZIP. |

`option_bytes.bin` chỉ được kiểm tra kích thước, SHA-256 và 8 cặp byte bù; không giải nghĩa hoặc thay đổi tuỳ chọn bảo vệ. Không quy kết chính xác hãng/model/revision MCU, loại EEPROM hoặc model DSP chỉ từ VID, chuỗi và bố cục thanh ghi.
