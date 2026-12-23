# ZAC-009 — chẩn đoán global, r31 và khởi động (ngoại tuyến)

## Kết luận

- Trên bản app `MLPH-EV1.03`, các nhánh USB `A2/09/02`, `04`, `05`, `06`, `15`, `34`, `40` đã được chứng minh tĩnh là **chỉ đọc tham số**. Không nhánh nào lưu EEPROM, đổi cấu hình âm thanh, apply hoặc phát USART2. Tuy nhiên **không hoàn toàn không tác dụng phụ**: parser ghi trạng thái phiên/hoạt động, ảnh hưởng lịch xử lý phím cục bộ; bộ gửi USB có nhánh timeout clear rồi set **PA8**. Không gộp các opcode A2 khác vào kết luận này.
- Người dùng báo trước đây H2/H3/H4/H6/H10 phát; hiện chỉ H3 phát full-range. Chưa chứng minh được một chế độ solo, một mask mute theo output, hay nguyên nhân triệu chứng. Có một gate **global** trên đường gửi USART2 và một đường chọn mode **global** điều khiển PB9. Hai nhóm mask rõ ràng trong MCU phục vụ lưu/nạp block theo output logic và chọn/hiển thị preset, không phải bằng chứng mute. `r31+2` là mã có phép scale ở USART1; `r31+0/+6` là byte độc lập chưa đủ căn cứ gọi mute/phase.
- Mọi kết luận hành vi dưới đây là **tĩnh**, trừ dữ liệu lịch sử ghi trong `export-01/manifest.json`. Export có version `MLPH-EV1.03` (`status=ok`) và address `01`, nhưng chỉ chứa group `03/04` được đọc từng block, không nguyên tử, không phải EEPROM và không được gắn với thời điểm xuất hiện triệu chứng H3. Không có capture frame mới, không truy cập thiết bị/mạng, không gửi lệnh live kể cả lệnh đọc, không sửa firmware, export hay thư viện.

## 1. Đường USB: header, dispatch và bằng chứng từng nhánh

Nguồn quyết định: flash `input/flash_64k.bin` và `verified-run/evidence/listing.tsv`; pseudocode `decompiled/{08007d78,080097a4,0800802c,0800982c}.c` dùng đối chiếu, không dùng số đối số suy đoán của decompiler làm bằng chứng. Hash nằm trong `read_queries.json` và được kiểm bởi `validate.py`. Đối chiếu thêm `security-deliverables/{protocol.md,firmware_report.md,memory_map.md}`.

**Khung dài app**, offset từ 0. Các giá trị `00` dưới đây dùng để chuẩn hóa mô tả ngoại tuyến, không phải kiểm tra bắt buộc của các arm này:

| Offset | Request chỉ đọc được chứng minh | Reply thành công |
|---|---|---|
| 0–3 | `77 77 77 EE` | như request |
| 4 | `A2` | `53` |
| 5 | địa chỉ logic hiện hành (`[0x20000227]`), không mặc định `01` từ export cũ | echo nguyên byte |
| 6 | `00` quy ước, không chọn slot/bank trong các arm này | echo nguyên byte trước normalize |
| 7 | `09` | `09` |
| 8 | opcode trong bảng dưới | echo nguyên byte |
| 9 | `00` quy ước, không có điều kiện `77` ở group `09` | echo nguyên byte |
| 10–11 | `00 00` quy ước, opaque, arm không dùng | echo nguyên byte |
| 12–13 | `00 00` (không payload) | `N` u16 LE như bảng |
| 14…13+N | không có với N=0 | payload nguyên byte từ nguồn chỉ định |
| 14+N / 15+N | XOR byte 4…13+N / `AA` | tương tự với N reply |

HID interrupt OUT `01`, IN `82`, report 64 byte, không Report ID trên dây. Khung dài `16+N`, padding 0 ở report cuối thiếu byte. App lấy dữ liệu EP1 tại `0x080061A0`, chuyển source=0 cho collector ở `0x080061B2–B6`. Collector so địa chỉ tại `0x08007E4C–56` (sai thì không dispatch), kiểm sync tại `0x08007DCA–7DEE`. `0x080097B4` gọi kiểm XOR, `0x080097C2–C8` kiểm đuôi; sai thì nhánh `52` ở `0x080097CA–D6` **trước** echo. Không phải reply đọc thành công.

`0x080097DC–0x080097F8`: echo nguyên byte 5…11 sang TX `0x20000592`. Đối số tại `0x0800980A–0E`: `r0=byte6`, `r1=byte7`, `r2=byte8`, `r3=byte9`, độ dài từ byte12–13 qua stack. Byte10 được giữ trong `r6` khi dispatch và byte11 qua `r12` trong đoạn echo; chúng không được arm đọc. `0x08008030–38` giữ byte6 trong `r6` và đổi giá trị >6 thành 0 nội bộ; các arm dưới không dùng giá trị đó, byte9, payload hay N request. `0x08008056–68` phân group rồi phân opcode theo `r4`; `0x0800853E–46` ghi type `53` rồi tail-call builder. `N` lấy từ halfword TX+12 (`0x08009866`, `0x080098A0`), không phải giá trị suy ra từ thanh ghi trả về trong pseudocode.

| Opcode | Nhánh / TBB (VA) | N; nguồn và xref |
|---|---|---|
| `02` | `08008068 → 08008262 → 08008586` (entry `FB`) | 8 (`08 00`); RAM `200019D8…DF`, 09/r0 raw; literal `080087AC`, load `0800858C`, store length `08008598`. |
| `04` | `08008068 → 0800825E → 080085E8` (entry `F9`) | 11 (`0B 00`); flash `08008000`, `MLPH-EV1.03` không NUL; literal `080087B0`, load `080085EE`, length `080085FA`. Export lịch sử xác nhận chuỗi, không có raw frame. Không áp dụng cho boot cùng VID/PID. |
| `05` | `08008068 → 0800825C → 0800859C` (entry `F8`) | 8 (`08 00`); `200019E0…E7` = `[080087AC]+8`, 09/r1 raw; load `080085A4`, length `080085B0`. Không ép zero như serializer USART2. |
| `06` | `08008068 → 0800825A → 080085B4` (entry `F7`) | 8 (`08 00`); `200019E8…EF` = `[080087AC]+0x10`, 09/r2 raw; load `080085BC`, length `080085C8`. |
| `15` | `0800805C/5E → 08008152 → 08008714`, **không TBB** | 1 (`01 00`); `20000227`, literal `080087D8`, load `08008716`, length `0800871A`. Chính địa chỉ đã cần để qua collector; bình thường bằng echo byte5 nếu địa chỉ không thay đổi. Không phải discovery hay chỉ số output. |
| `34` | `08008528/2A → 08008602 → 08008768`, **không TBB** | 1 (`01 00`); `2000022F`, literal `080087F4`, load `0800876A`, length `0800876E`. Metadata preset, không phải chỉ số output, không chứng minh slot thực sự đã được nạp lúc startup. |
| `40` | `0800852C–30 → 08008774`, **không TBB** | 50 (`32 00`); `200019A6…D7`, literal `080087F8`, load `0800877A`, length `08008786`. Bảng opaque liên quan resend r31; 66 byte khung, 64+2 qua hai report. |

TBB tính đích từ `0x0800806C + 2*entry` đọc trực tiếp flash. Với các arm đã chọn, traversal từ đích thực đến `0x0800853E` chỉ có copy (hoặc load một byte), store vùng TX và ghi N; không call phụ, không rẽ theo data/state, không kiểm cờ session riêng như một số opcode khác. Các arm RAM không đi qua EEPROM hoặc serializer: giá trị có thể đã được EEPROM, USART1/2 hoặc main loop cập nhật, nhưng bản thân query chỉ đọc giá trị tức thời. Không giả định nhiều query tạo snapshot nguyên tử. Ví dụ ngoài phạm vi: `A2/09/42` gọi `080087FC` tại `0800864E`, không coi là read-only; cũng không dùng biến thể A2/04 không đúng nhánh đọc RAM vì có đường apply/EEPROM (`080084A8/080084C4`).

### Tác dụng phụ chung, không phải tác dụng riêng của opcode

- Collector chốt `frame-ready=1` ở `0x20000162`, set `0x20000166`, clear counter `0x2000017E` (`08007E56, 08007E5C, 08007E5E`); foreground clear `frame-ready` ở `080097B2`. `0800C244` clear cờ hoạt động sau quá 500 tick main; trong thời gian cờ=1, nhánh `0800C266–2A8` bỏ qua `08007090` và zero một số biến xử lý cục bộ (`20000211`, `20000010`, `20000004`, `2000021A`). Vì thế polling liên tục có thể thay đổi cách quan sát thao tác phím. Lịch EEPROM/retry USART2 nền chạy riêng không phải tác dụng trực tiếp của arm đọc.
- Builder `0800982C–0800988A` ghi scratch, XOR, đuôi; source 0 đi `080098A0 → 08009FDC`, ghi USB PMA `0x118`, set EP2 TX valid (`0800A00A/10`, `0800A078/7E`). Nếu EP2 vẫn ở STAT_TX=`0x30` tới ngưỡng vòng `0x30D40` (`0800A038–40` hoặc `0800A0A6–AE`, literal `0800A0B8`), **clear PA8** (`0800A022` hoặc `0800A090`), gọi hàm chờ với tham số 100 rồi **set PA8** (`0800A034` hoặc `0800A0A2`). GPIOA `40010800` từ literal `0800A0B4`, mask `0100` từ `08009FF8`. Không có nhánh PA8 này trên đường TX USB hoàn tất bình thường. Đây là thao tác chung của transport khi chờ quá hạn, không chứng minh tên tín hiệu hay tác dụng audio. `04` lịch sử không chứng minh các nhánh timeout đã xảy ra hay chưa.

## 2. Global, chọn nguồn, GPIO và các loại mask

Ký hiệu G0/G1/G2 = record 8 byte tại `200019D8`, `200019E0`, `200019E8`. A1 dưới đây chỉ là xref nội bộ chương trình, không đưa khung/payload gửi hoặc thao tác ghi:

| Đường nội bộ | RAM / EEPROM và tác dụng |
|---|---|
| `A1/09/02` (`0800A57A–A634`) | Cập nhật G0, lưu 8 B tại EEPROM `0390`. So sánh **cả G0+0 và +1** cũ/mới ở `0800A602–A614`; nếu một trong hai đổi, gọi `0800A0C0` bằng G0+0. Nếu cả hai không đổi, vẫn gửi 09/r0 qua USART2 tại `0800A62A` nhưng không chạy nhánh PB9. |
| `A1/09/05` (`0800A636–A672`) | Cập nhật G1, gửi 09/r1, lưu 8 B EEPROM `0398`, đặt bộ ba resend. |
| `A1/09/06` (`0800A674–A6A8`, store `0800A680`) | Cập nhật G2, gửi 09/r2, lưu 8 B EEPROM `03A0`; không thấy diễn giải từng byte trong arm. **Bulk thường không phát G2**; RAM sau startup có thể khác cấu hình peer ở G2. |
| `A1/09/40` (`0800A95E–A9B4`, nhánh `0800A9C8/A9D4`) | Copy 50 B vào `200019A6`, lưu EEPROM `0355`, gửi lại r31 cho output logic 0…5; biến thể chỉ đổi `200001C1` trong header USART2. Không có phép ghép 50 byte vào payload r31, không có predicate solo hay mute theo bảng trong arm. Startup `08006E0A–E14` đọc bảng này; chưa có bằng chứng nó tự áp một mask khi khởi động. |
| Metadata | `0800A1A0` nhánh group `09` tương ứng giữ `20000227` ở EEPROM `0014` và `2000022F` ở `0010` (pseudocode `0800a1a0.c` dòng 237–240, 415–419). `15` và `34` đọc RAM, không phải lệnh đổi địa chỉ hay chọn preset. |

- **PB9, toàn cục:** `0800A0C0` giữ G1+6 (`200019E6`); nếu đúng 1, tạm zero và gửi 09/r1. TBB `0800A0EC` có duy nhất mode 2 set PB9 tại `0800A102`; 0,1,3,4,5, mặc định clear tại `0800A0F6/FC/108/10E/114/11A`. Base GPIOB `40010C00` (literal `0800A160`), mask `0200`; clear ghi BRR `+14`, set ghi BSRR `+10` (`080066A4/A8`, offset hex). Sau switch gửi 09/r0 (`0800A12A`), khôi phục G1+6 (`0800A134`), phát 09/r1 (`0800A13C`). Không có chỉ số output. Startup gọi nó tại `08008F2C`; đường USART1 thay mode cũng lưu G0 rồi gọi nó (ví dụ `0800B64C/652`, `0800B6C0/6C6`), đường phím cục bộ có nhánh đổi 1↔3 (`080071…`, call `080071C0`).
- **PB8, input override toàn cục:** `0800C324–C37A` đọc GPIOB IDR mask `0100`; lần đầu lên 1 lưu mode hiện hành vào `20000003`, ép G0+0=2 và gọi switch nếu cần. Sau khi thấp quá 500 tick, phục hồi mode lưu nếu khác. Đường này **không lưu EEPROM**. ISR `080095E4–080096…` cũng lấy PB8 và cập nhật bộ đếm/trạng thái, không biến PB8 thành gate theo output. Mode đọc ở `02` có thể là override tạm; không đồng nhất với byte đã lưu trong EEPROM.
- **Gate G1+6 và peer status:** serializer `0800999C–080099B8` chỉ ép byte đầu G1 xuống 0 trên USART2 khi G1+6=0, không đụng RAM G1+0 hay byte +1; group 09/r0 mirror G0+0 sang `200001D7`. Đường USART1 `0800B7FE–0800B89E` có cập nhật G0+3/lưu G0 và tạm zero/khôi phục gate trong lúc resend global. Trong handler USART2 RX `08009C30`, khi byte trạng thái peer đổi, `status & 0x30` điều khiển **bit `0x02` của G0+2** (`08009C7C–9A`), không kiểm r31 hay áp mask từng output. Nhánh startup ép G0+2=1 sau đọc G0 với cả hai mức PA15 (`08006E82–E90, 08006F6C`). Không gán tên mute, nguồn cụ thể hay polarity audio cho các byte này.
- **Các mask dễ nhầm với mute/solo:** `20000238` là dirty-save, `2000023A` là chọn block khi load; bit output `0x20<<i` được chọn bằng vòng `1<<bit` tại `08007484–8C`/`08007704–0A`. `0x600` là bit của hai output logic 4/5 khi cập nhật mức cặp (UART1 `0800B374`). Mask `200001D6`: `08007250` cập nhật bit cao `0x40/80/C0` theo mode và bit thấp `0x3F` theo **metadata preset** `2000022F` và preset tạm/offset `200001B9/2000020C`; thao tác nhấp nháy/chọn bit tại `080072E0–08007330`. Main kiểm bit thấp trước quyết định gọi **chọn preset** (`0800C3B6–DC`), ISR chuyển byte tới `0800677C` (`080095AE`, đích chỉ `BX LR` trong image này). Không có xref từ các mask này tới một test tắt từng lane âm thanh.
- **GPIO chung lúc startup, không gán tên connector/reset/mute:** GPIOA `40010800`, GPIOB `40010C00`, GPIOC `40011000` từ bảng `08008FAC–B4`. PB4 `0010` và PC14 `4000` clear ban đầu (`08008D26/D4E`); PB4 set trước restore (`08008E74`), timeout peer pulse PC14 low/high (`08008EB0/EC2`) rồi PB4 low/high (`08008ECA/ED8`). PC15 `8000` clear `08008E08`, set sau peer ready `08008F24`; PA6 `0040` clear `08008DAC`, set sau bulk `08008F38`; PB5 `0020` clear `08008E3C`, set cuối `08008F9E`. Các thao tác khác: PB2 `0004` clear `08008D2E`, PB10 `0400` clear/set `08008D9C/DC8`, PA5 `0020` clear/set `08008DA4/DBA`, PA8 clear `08008D70` ngoài timeout USB đã nêu. PB6/PB7 là bus I²C mềm của EEPROM (`08006AA4/08006A68`), không phải mask output. Không thấy nhánh GPIO của startup lặp theo output; thiếu sơ đồ/đo mức thật để gán chức năng điện.

## 3. Record 31, UART1/2, lưu và startup

`B(i)=0x20000DA6+0x128*i`, r31 ở `B+0xF8` và r33 ở `B+0x108`. `080098EC → 08009986–99CA → 08009A4C` đọc đủ 8 byte của bất kỳ record group 04 được caller chọn, gửi nguyên thứ tự qua USART2 (`40004400`, DR+4; literal `08009A6C`, store `08009E68`). `200001C1` đi vào header, **không nằm trong r31** (`08009962`); không thấy mask nội dung r31 trong serializer. IRQ USART2 nhận kênh trạng thái riêng, không đọc lại r31 từ peer. USART1 (`40013800`, `08009C04/08009A70`) có parser/foreground riêng trong `0800AAA4`; không dùng nhầm header USB cho nó.

| Trường r31 | Consumer đã xác định và giới hạn |
|---|---|
| +0 `B+F8` | Copy record/block generic (`0800A3F4–A410`, `080073F8`, HID live read `0800822A–3C`, UART2 `08009998`). Không thấy test riêng của MCU; 0/1 lịch sử không cho biết polarity, mute hay solo. |
| +1 `B+F9` | Cùng đường copy/lưu/phát; chưa thấy consumer đặc thù, không suy là padding hoặc cờ. |
| +2…+3 `B+FA` | `u16 LE`; UART1 đọc chia 10 và lấy byte thấp ở `0800ADAC–ADB8`, hoặc chia 10 từ output logic 4 rồi phát hai byte ở `0800B04A–B060`. Đường chỉnh mức suy ra tĩnh: mã byte ×10 (`0800AC74–AC90`), cặp logic 4/5 (`0800B334–B360`); helper step `0800AB58–AB92/0800AC28–32` tăng 1 nếu <600, giảm 1 nếu khác 0. Phân nhánh +/- chọn trên điều khiển UART1, không phải toggle của r31+0/+6, và không suy đơn vị dB. Giá trị 600 lịch sử trả mã 60 ở đường đọc UART1; USART2 vẫn `58 02`. |
| +4…+5 `B+FC` | Cùng đường copy/lưu/phát; chưa có phép thử bit, không gán delay hay hệ số. |
| +6 `B+FE` | Cùng đường copy/lưu/phát; khác riêng logic 0 trong export. Không đồng nhất với **G1+6** (địa chỉ tuyệt đối khác, consumer khác). |
| +7 `B+FF` | Cùng đường copy/lưu/phát; mã 06 trong cả 10 block lịch sử và mẫu flash, chưa gán enum hay tên. |

Các xref UART1 chỉnh mức đặt pending `200001D8`, reset counter `200001F4`, OR dirty mask `20000238` (`0800ABA0–ABB6`, `0800ACA4…`, `0800B36A–378`). Main quá 20 tick gọi `080073F8` lưu slot 0 (`0800C2AA–2BC`); xref resend nền dùng bộ ba group/block/record tại `200001E4…E6` (`0800C2EA`), không tạo hệ số DSP. Đường copy nguyên record A1/04 cũng lên lịch khi hợp lệ (`0800A412–A486`); không coi UART1/USB gửi hay nhận ACK là bằng chứng DSP đã nhận/áp r31.

**EEPROM và kiểm tra dữ liệu.** Wrapper đọc `08006A10 → 080069A0` và ghi chia trang 64 B `08006B48 → 080067E0` dùng địa chỉ word hai byte, I²C 7-bit `0x50`. EEPROM group 04 block `i` bắt đầu tại `0x09A0 + slot*0x1120 + i*0x128`; r31 lệch `0xF8`, r33 lệch `0x108` (slot 0 block 0: `0x0A98`/`0x0AA8`). `080073F8` test mask chọn block, load block 296 B (`08007758–66` ví dụ block 0), ghi 296 B hoặc một record 8 B theo cờ `20000200` và chỉ số `20000201` (ví dụ `08007686–B6`); mask clear sau vòng. Các nhánh r31 UART1 tìm thấy đặt cờ ghi **cả block**, không phải read-modify-write mask mute. `08007C34` xem tên preset `20001936+0x10*slot` có ít nhất một byte trong `21…7E` hay không, không phải checksum nội dung. Trong `08007370`, nếu có tên hợp lệ thì load EEPROM; nếu không thì copy mẫu flash (`08007928–92`, bảng `0800799C…79C0`). Sau đó **bulk, lưu lại slot 0**, copy 15 byte tên sang metadata slot 0 ở EEPROM `0080`, cập nhật byte `0010` nếu thay đổi (`0800739C–DE`).

**Thứ tự khởi động gốc** (nhánh bình thường, không thực thi):

1. App reset `08005100` → system/CRT/scatter → main `0800C1EC`; `0800C1F4` đặt VTOR, `0800C1FE` vào `08008CC4` để setup GPIO, USB, I²C mềm, USART, rồi `08008E78 → 08006BC4` restore.
2. Restore dùng ba marker EEPROM **thay thế nhau**, không phải CRC/cả ba phải đúng: `EEPROM[1]==BA` hoặc `EEPROM[2]==BB` hoặc `EEPROM[3]==BC` vào restore (`08006BEE–08006C14 → 08006CF0 → 08006E04`). Nếu cả ba không khớp, firmware tự tạo vùng tên/preset 0…6 từ mẫu và các mặc định global (G0+0=4, G1 word đầu=60, G1+6=1; `08006C1C–C8A`) rồi lưu marker (`08006D…–E00`). Đây là hành vi fallback theo code, không khẳng định nó đã xảy ra trên thiết bị của người dùng. Không thấy CRC/checksum lưu kèm hay kiểm trên các đường đọc/ghi global, bảng 50 B, block preset đã truy; XOR HID và XOR serializer không phải CRC EEPROM. Không suy EEPROM còn nguyên chỉ vì marker/tên hợp lệ.
3. Nhánh restore đọc bảng 50 B `0355`, tên ở `0080+0x10*slot`, **load block output từ slot 0** bằng mask `FFFF` (`08006E44–E4E`), **trước** khi đọc byte metadata `0010` (`08006F00–F06`). Sau đó đọc cấu hình phụ và 24 B global `0390…03A7` (`08006E76–E7E`); G0+2 bị ép 1 như trên, logical address đọc từ `0014` (`08006EF2–EFA`, clamp thành 1 nếu ngoài 1…250 ở `08006F5E–66`); G1+6 bị ép 1 sau load (`08006F5C`). Không thấy chọn lại slot theo byte metadata vừa đọc trong chuỗi startup này.
4. Startup gửi probe r31 logic 0 từ RAM (`08008E94–E9A`), chờ status `200001C0` (`08008F0C–10`). Peer RX thấy marker `5A` thì set `200001BF/C0` (`08009CA0–A6`); không phải ACK đã xác thực từng record DSP. Timeout thử lại GPIO như trên; sau 5 lần đi nhánh reset (`08008EE4–08008F0A`), không phải nhánh bình thường tiếp tục boot với duy nhất một output.
5. Peer ready → PC15 set → switch global theo G0+0 → bulk `08008F30 → 08006BC0 → 080089E0`; PA6/PB5 set theo mốc trên. Bulk set `200001C1=1`, giữ/zero G1+6 (`080089F0–F6`), gửi 09/r1 rồi 09/r0, rồi **10×36** record 04 ở `08008A24` (r00…r35, có r31/r33, không có r36), khôi phục G1+6 và gửi 09/r1 lần nữa (`08008A3E–54`), clear cờ header. Không kiểm `r31+0/+6`, không bỏ output theo mask trong vòng bulk. `08007370` gọi cùng bulk sau đổi preset; startup và apply có thể thay đổi gate tạm thời mà RAM cuối vẫn giống trước. UART2 trace downstream mới có thể bác bỏ giả thiết peer nhận/áp thiếu; không dùng số tick tĩnh để kết luận timing hiện trường.

## 4. Liên hệ với H3 và phép đo tiếp theo

Kiểm lại file raw độc lập với báo cáo DSP cũ (`inspector-results/export-01-report-vi.txt`, mục 3–5). Trong export, `r31+0=0` ở logic 0,1,3,5,9 và `=1` ở 2,4,6,7,8; `+6=1` chỉ logic 0. `+1/+4/+5=00`, `+2…3=58 02`, `+7=06` tất cả. Mẫu flash có `+0=1`, `+6=0` tất cả: đó là mẫu, không phải máy ở trạng thái tốt. `r33`: logic 0…3 có lane 4…7 khác zero, 5 có lane 2/3, 9 cả tám lane, 4/6/7/8 toàn zero. Ở mẫu flash mỗi block chỉ có một lane khác zero; 100 là byte quan sát, không phải % hoặc đơn vị vật lý. `r32` có nhóm mã biên trên 100 ở logic 4/8/9 và mã biên dưới 1000 riêng logic 5; khả năng lọc mạnh khác với mất tiếng, nhưng mã không chứng minh cutoff đo được.

Hai giá trị `r31+0` chia đều mười output logic trong snapshot; không tự giải thích đúng một cổng phát. `+6` khác riêng một logic cũng không chứng minh solo vì chưa biết nghĩa byte, không có mapping H→logic và không biết snapshot có cùng thời điểm. Hai giả thuyết khác đáng phân biệt là route/mix không nhận đúng lane từ mode nguồn hiện thời, và mất/giới hạn dải ở peer hoặc đường analog sau DSP. Cũng cần phân biệt gate toàn cục, slot 0 đã lưu khác tên preset và lỗi áp sau startup. Không thể xếp hạng chắc chắn chỉ từ export; đặc biệt không gán logic 2 cho H3.

**Bước đo tối thiểu, chỉ quan sát, không gửi lệnh:** xin bản capture thụ động đã có (hoặc khi được phép sau đợt này) của cùng tín hiệu đang phát trên H3 và một ngõ trước đây hoạt động, chẳng hạn H2, cùng thời điểm; so phổ/mức để tách “im” khỏi “có tín hiệu nhưng bị cắt dải”. Nếu có log sẵn cùng thời điểm, đối chiếu mode/r1 (`02`/`05`), preset (`34`) và r31/r32/r33 của cả mười output logic; thêm trạng thái PB8/PB9 hoặc trace thụ động USART2 nếu cần phân biệt override nguồn với peer không áp. Không polling trong thao tác phím, không đề xuất đổi preset/gate, không reset để thử, và không gửi lệnh cho phép đo trong lần này.

## 5. Tái lập

Từ work root: `python3 global-diagnostics/validate.py`. Chỉ stdlib, chỉ đọc flash/listing/manifest/bank files. Kiểm raw Thumb TBB/branch/literal/loop-length cho allowlist, xref bảng TX và GPIO timeout, hash từng block và template pointer, anchor startup/marker/dirty mask. Không mô phỏng peer, không gửi fixture vào thiết bị, không thay thế hardware verification. `inspect_evidence.py` có thể in dải VA từ listing hoặc đọc word flash tại địa chỉ đã dẫn. Đã chạy lại `security-deliverables/verify.py` với `coordinator-replay` và `cmp` hai JSON inspector có sẵn, không tạo replay mới.
