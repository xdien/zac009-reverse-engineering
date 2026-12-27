# ZAC-009 / MLPH-EV1.03 — DSP-side firmware research feasibility

Ngày: 2026-12-27
Phạm vi: read-only research; không truy cập thiết bị, không ghi firmware, không gắn debug, không inject UART, không chạy thêm thí nghiệm tham số.

Bằng chứng MCU-side dùng trong báo cáo này là kết quả đã được xác minh trước đó:
`VERIFIED_STATIC` từ `flash_64k.bin` + `OFFLINE_EMULATED` bằng Unicorn. Báo cáo
không lặp lại các thí nghiệm threshold của TEST-014/TEST-015.

Quy ước:
- `VERIFIED_STATIC`: xác minh từ code/dump/tài liệu tĩnh.
- `VERIFIED_RUNTIME`: đã quan sát trên thiết bị thật trong các phiên trước.
- `HYPOTHESIS`: suy luận có căn cứ nhưng chưa chứng minh trên board này.
- `UNKNOWN`: chưa đủ bằng chứng.

---

## 0. Kết luận điều hành

1. **Không thể xác nhận bằng chứng vật lý chip nào nhận USART2** chỉ từ các
   dump hiện có. Bằng chứng mạnh nhất hiện tại nghiêng về **TMS320D703**:
   board có `TMS320D703 + 2×PCM3168`, trùng kiến trúc CHS DCP812
   (`TMS320-703*1 + PCM3168*2`), trong khi `ADSP-21488` là một DSP khác
   (SHARC) có UART riêng. Tuy nhiên chưa có netlist/continuity hay ảnh cận
   pin đủ rõ để loại trừ ADSP-21488. Kết luận: `UNKNOWN` ở mức vật lý;
   `HYPOTHESIS` ưu tiên TMS320D703.
2. **39VF040 gần như chắc chắn là boot/program flash song song của
   TMS320D703** (và có thể chứa cả image cho ADSP-21488 nếu D703 boot SHARC).
   Đây là `HYPOTHESIS` mức cao: D703 thuộc lớp DSP cần nonvolatile memory
   ngoài (chưa có datasheet để xác nhận có flash nội bộ hay không), và
   39VF040 là parallel NOR 512 KiB. Chưa có dump 39VF040 nào.
3. **Không dump hiện có nào chứa DSP executable code.** Tất cả đều là STM32
   flash/RAM hoặc parameter EEPROM banks; không có file ~512 KiB nào khớp
   39VF040, không có ELF/LDR/SREC/HEX cho DSP, không có magic nhận dạng
   firmware ADSP/TI.
4. **ADSP-21488 boot được tài liệu hóa tương đối rõ** (SPI slave/master, AMI
   8-bit flash, no boot; package 100-lead không có external port, 176-lead
   mới có). **TMS320D703 không có datasheet công khai**; chỉ có thể dùng
   analogy họ TMS320C672x cho EMIF/NOR boot, chưa được xác minh trên D703.
5. **F=0/F=1 chưa thể chứng minh ảnh hưởng phía DSP.** Ở MCU, F chỉ là byte
   10 của frame 5A, được đưa vào checksum; không có branch theo F. F=0 vẫn
   cho r17/r31/r33/r34 tác dụng runtime, nên F không phải “cổng apply toàn
   cục”. Vai trò batch/force/commit phía DSP là `HYPOTHESIS`.
6. **Nguyên nhân r35 không có tác dụng quan sát được nhiều khả năng nằm ở
   DSP-side mapping/feature hoặc đường tín hiệu làm việc**, không phải lỗi
   forwarding MCU. Chi tiết xếp hạng ở §9.
7. **Phương án khả thi nhất bằng thiết bị hiện có chỉ là passive capture**
   (logic analyzer/oscilloscope đã có) để xác định chip đích và boot bus.
   Muốn **lấy được firmware DSP** cần thêm parallel NOR reader/adapter hoặc
   JTAG emulator; phương án thực tế nhất là đọc 39VF040 từ donor board, hoặc
   đọc in-circuit qua adapter sau khi có biện pháp bảo vệ bus.

---

## 1. Bảo tồn MCU offline emulator làm công cụ regression

Đã có trong repo và được giữ lại:

- `python-zac009/tools/mcu_a1_offline_emulator.py`
- `python-zac009/tests/test_mcu_a1_forwarding.py`
- `python-zac009/docs/mcu-a1-offline-emulator.md` (hướng dẫn cài đặt, phạm vi,
  stub và giới hạn)
- `mcu-to-dsp-track-d-offline-emulation.md` (báo cáo Track D gốc)

Trạng thái kiểm tra ngày 2026-12-27:

```text
/home/xdien/.hermes/cache/scratch/chip-word-gold/trackd/venv/bin/python \
  python-zac009/tests/test_mcu_a1_forwarding.py -v
Ran 5 tests ... OK
```

Yêu cầu tùy chọn: `unicorn==2.1.4` trong venv riêng; Core SDK vẫn stdlib-only.
Harness chạy real instructions của parser, dispatcher, handler và serializer,
stub ACK USB, EEPROM write, preset probe, USART2 SR; không mô phỏng IRQ/DMA,
baud timing hay DSP response. Đây là regression tool cho MCU-side frame
generation, không phải bằng chứng wire-level hay DSP acceptance.

---

## 2. Review firmware dump, ảnh board, chip inventory và kiến trúc boot

### 2.1 Firmware dump hiện có

| File | Kích thước | SHA-256 | Nội dung |
|---|---:|---|---|
| `verified-run/input/flash_64k.bin` | 65.536 B | `97a5085c2266c5662e2079731440930fd150f8213fad218578b5ded06b4b2386` | STM32F103C8T6 bootloader + application `MLPH-EV1.03` |
| `verified-run/evidence/app_init_ram.bin` | 20.480 B | `1c133769bcfd41b77d097dd8124a4415c53936f8106e0f442eba404622882642` | RAM snapshot lúc app init |
| `verified-run/evidence/boot_init_ram.bin` | 20.480 B | `cfea9f285fe4b83c6fd83d3ce084a151adfcbbd678a8f35defa1dd418171ae72` | RAM snapshot lúc boot init |
| `python-zac009/export-01/all-banks.bin` | 4.400 B | `0940f06e59757228889357bb89641b063c5b6c6a75c035b05641d53df9299d6c` | Nội dung EEPROM/preset banks 3+4 |
| `python-zac009/export-01/bank-03.bin` | 1.440 B | `52dbd4365b026555e3382c056240376d3aa319c7e46c1aa7c38caa4883570517` | Parameter/config bank 03 |
| `python-zac009/export-01/bank-04.bin` | 2.960 B | `f11f8713d85faef971c1391476781f3b3a81c2d93cea28926f92a12c0b61ad72` | Parameter/config bank 04 |
| `preset-mode4/bank-04.bin` | 2.960 B | — | Parameter/config, không phải DSP code |

Các file từng có trong archive ban đầu như `flash_128k.bin`,
`option_bytes.bin`, `flash_size.bin` hiện không có trong workspace; dù có thì
chúng cũng là dữ liệu STM32, không phải firmware DSP.

Kiểm tra toàn repo: không có file 400–700 KiB nào ngoài 2 file WAV; không có
file `.elf`, `.hex`, `.srec` cho DSP; `flash_64k.bin` không chứa các chuỗi
`ADSP`, `SHARC`, `TMS`, `LDR`, `loader`, `39VF`, `MLPH` (ngoài vùng code
STM32 đã biết).

### 2.2 Ảnh board và chip inventory

Các ảnh board ban đầu không còn file gốc trong workspace hiện tại; bằng chứng
ảnh chỉ còn mô tả từ phiên phân tích trước. Vì vậy package/pin-1 và dấu chân
chính xác cần ảnh mới hoặc kiểm tra trực tiếp trước khi dùng cho continuity.

Inventory đã ghi nhận:

| Linh kiện | Vai trò suy luận | Ghi chú |
|---|---|---|
| STM32F103C8T6 (48-LQFP) | MCU điều khiển USB HID, EEPROM, UART | Firmware `MLPH-EV1.03`, 64 KiB flash |
| AT24C256 / ATML H747 (8-pin) | EEPROM cấu hình/preset | I²C bit-bang; không phải code DSP |
| ATS2825 | Bluetooth audio SoC/module | Đường âm thanh riêng |
| PCM3168(A) ×2 | ADC/DAC đa kênh | CHS DCP812 dùng đúng 2×PCM3168; hệ 48 kHz/24-bit |
| TMS320D703 | DSP audio TI (CHS platform) | Không có datasheet công khai; nhiều khả năng là DSP nhận record |
| ADSP-21488 | SHARC floating-point DSP | Có UART/SPI/AMI; package 100/176-lead chưa xác nhận |
| 39VF040 | 512K×8 parallel NOR flash | 19 address + 8 data + CE/OE/WE; không phải SPI flash |
| TPA3116 + TDA7850 | Amplifier output stages | Khoảng 8 kênh công suất; 10 kênh output tổng thể |

Kết luận inventory: board là thiết kế lai/ODM có **hai DSP**; không nên đồng
nhất `DSP` với duy nhất ADSP-21488 hay duy nhất TMS320D703 khi chưa trace
chân.

---

## 3. Chip nào nhận và interpret frame STM32 USART2?

### 3.1 Phần đã xác minh ở MCU

`VERIFIED_STATIC`:
- USART2: PA2 TX, PA3 RX, 57600 8N1, BRR `0x0271`, IRQ 38.
- Frame ra USART2 là 24 byte `5A 5A 5A EE 51 01 03 04 ...`; payload 8 byte
  được giữ nguyên, F flag ở byte 10 và đi vào XOR checksum.
- MCU không đọc/parse firmware DSP; ACK `0x51` là ACK nội bộ sau khi TX.
- Nhận từ DSP là frame `7F 7F 7F ... 5A` qua `0x08009C30`; parser này không
  có record ID/status/CRC đầy đủ, nên không thể dùng nó để đọc firmware.

### 3.2 Đối chiếu board

`VERIFIED_STATIC` (public platform data):
- CHS DCP812: `DSP platform: TMS320-703*1`, `AD/DA: PCM3168*2`, 8 vào/12 ra,
  48 kHz/24-bit, 31-band EQ, slope tới 48 dB/oct.
- CHS DCP1212/DCP1414 cùng dòng 31-band; một số model dùng `ADAU1450` thay
  thế, cho thấy CHS có nhiều nền tảng DSP khác nhau, không thể lấy DCP680
  (ADAU1450) làm proof cho ZAC-009.

`HYPOTHESIS`:
- **Ưu tiên 1 — TMS320D703 nhận USART2:** vì inventory `TMS320D703 + 2×PCM3168`
  trùng khớp nền tảng DCP812; DCP812 dùng D703 làm DSP 31-band và protocol
  5A/record group 4 có cấu trúc phù hợp với bảng EQ/parameter nhiều block.
  Thêm nữa 39VF040 là external flash cần cho D703 khởi động.
- **Ưu tiên 2 — ADSP-21488 nhận USART2:** ADSP-21488 có UART và đủ tài nguyên
  cho matrix/EQ/limiter; nếu firmware MCU được thiết kế cho nền SHARC thì
  USART2 có thể đi trực tiếp vào SHARC, còn D703 chỉ là coprocessor EQ.
  Không có tài liệu public nào cho thấy CHS ghép D703 + 21488, nên giả thuyết
  này yếu hơn nhưng chưa bị loại.

`UNKNOWN`: không có netlist, không có ảnh cận pin, không có continuity đo
PA2/PA3 tới UART pin của từng DSP. Do đó câu trả lời chính xác hiện tại là:
**chưa xác định được bằng chứng vật lý; ưu tiên TMS320D703; cần một phép đo
continuity hoặc passive capture để chốt.**

Cách chốt rẻ nhất (khi được phép tiếp cận phần cứng):
1. Xác định chân UART TX/RX của TMS320D703 và ADSP-21488 (cần ảnh/package và
   datasheet; D703 có thể phải trace trực tiếp từ chip).
2. Đo continuity PA2/PA3 của STM32 tới các chân UART ứng viên (nguồn tắt).
3. Nếu vẫn mơ hồ, capture passive PA2 khi host gửi một lệnh read-only đã biết
   và đối chiếu với chân TX của từng DSP.

---

## 4. Kiến trúc boot của ADSP-21488 và TMS320D703

### 4.1 ADSP-21488

`VERIFIED_STATIC` (Analog Devices datasheet/product page):

- SHARC 400 MHz, 32/40-bit floating point, 3 Mbit on-chip RAM; 2×SPI, UART,
  TWI, 8×SPORT, AMI/SDRAM controller trên package 176-lead.
- Package 100-lead **không có external memory port** (không có AMI/SDRAM).
  Package 176-lead mới có external port.
- Boot mode chọn bởi `BOOT_CFG2:0`:

| BOOT_CFG2-0 | Chế độ |
|---|---|
| `000` | SPI Slave Boot |
| `001` | SPI Master Boot |
| `010` | AMI User Boot (8-bit flash) |
| `011` | No boot (chạy từ internal ROM sau reset) |
| `1xx` | Reserved |

- Với SPI Master Boot, boot ROM đọc boot kernel từ SPI flash rồi nạp
  application loader; với AMI User Boot, flash song song 8-bit là nguồn boot.
- JTAG: chuẩn 14-pin ADI; trên 176-lead có các chân JTAG (TCK/TMS/TDI/TDO/
  TRST/EMU); cần emulator ADI (ICE-1000/ICE-2000) hoặc tương thích. Chưa xác
  nhận header/pad trên board này.

Suy luận cho board:
- Nếu ADSP-21488 là **100-lead**, nó không thể boot trực tiếp từ 39VF040 qua
  AMI/SDRAM; 39VF040 gần như chắc chắn thuộc TMS320D703, còn SHARC phải boot
  qua SPI (từ D703/MCU hoặc SPI flash riêng không có trong inventory).
- Nếu ADSP-21488 là **176-lead**, nó có thể boot từ 39VF040 bằng AMI mode
  `010`; khi đó cần xem chip select của 39VF040 thuộc D703 hay SHARC để chốt.
- Package thực tế của ADSP-21488 **UNKNOWN** từ dữ liệu hiện có.

### 4.2 TMS320D703

`UNKNOWN` / tài liệu công khai:
- Không tìm thấy datasheet hay user guide công khai của TI cho
  `TMS320D703`/`TMS320D703E002BRFP`; các kết quả chủ yếu là broker/listing.
- CHS ghi `DSP平台: TMS320-703*1` cho DCP812, cho thấy đây là DSP audio ứng
  dụng 31-band, nhưng không công bố sơ đồ boot hay EMIF.
- Không nên áp dụng máy móc định dạng LDR của ADSP-21488 cho D703; cũng
  không nên khẳng định D703 dùng đúng boot ROM của TMS320C672x.

`HYPOTHESIS` (theo họ TMS320C672x và cách board được thiết kế):
- D703 boot từ external parallel NOR flash trên EMIF, sau đó copy/execute
  application trong SDRAM hoặc internal RAM; 39VF040 là ứng viên trực tiếp.
- Có thể có secondary bootloader trong 39VF040; image có thể chứa code cho
  D703 và/hoặc image SPI để boot ADSP-21488.
- Boot pins, tốc độ EMIF, ready/busy, address map, checksum và định dạng image
  của D703 là **UNKNOWN** cho tới khi đọc được 39VF040 hoặc tìm được tài liệu
  từ CHS/ODM.

---

## 5. Vai trò của 39VF040

`VERIFIED_STATIC` (datasheet):
- 512K × 8 bit = 524.288 byte = 4 Mbit parallel NOR flash.
- 19 chân địa chỉ (A0–A18), 8 chân dữ liệu (DQ0–DQ7), CE#/OE#/WE#, 3.3 V;
  không phải SPI flash, không thể đọc bằng programmer SPI thường.

`HYPOTHESIS` (mức cao):
- **39VF040 là `HYPOTHESIS` mức cao cho nonvolatile boot/program store của
  TMS320D703.** Lý do: D703 thuộc lớp DSP cần external boot memory (không có
  datasheet công khai để xác nhận flash nội bộ); CHS D703 platform thường
  dùng parallel NOR + SDRAM; ADSP-21488 có thể boot SPI slave từ D703/MCU.
- Không loại trừ khả năng 39VF040 chứa **cả** code D703 và image boot cho
  ADSP-21488 (512 KiB đủ chỗ cho cả hai), hoặc chứa bảng coefficient/UI data.
- Nếu 39VF040 có đúng 1 chip select duy nhất, nó chỉ thuộc một chip; muốn
  chứng minh phải trace CE#/OE#/WE# và địa chỉ tới D703 hay SHARC.

---

## 6. Dump hiện có có chứa DSP executable code không?

**Không** (`VERIFIED_STATIC` trên các artifact hiện có):
- `flash_64k.bin` = toàn bộ flash STM32, 64 KiB; code STM32 boot + app đã
  được disassemble; không có image DSP.
- `app_init_ram.bin`/`boot_init_ram.bin` = 20 KiB RAM snapshot của STM32.
- `bank-03.bin`, `bank-04.bin`, `all-banks.bin` = parameter EEPROM banks.
- Không có file 524.288 byte hoặc 512 KiB nào khớp dung lượng 39VF040; không
  có file nào có header/đuôi nhận dạng firmware DSP.

Vì vậy muốn nghiên cứu DSP-side thực sự phải có thêm một trong hai nguồn:
1. dump 39VF040 (512 KiB), hoặc
2. đọc bộ nhớ chương trình DSP qua JTAG/debug interface (nếu mở).

---

## 7. Phương án lấy firmware DSP không phá hoại bằng thiết bị hiện có

Thiết bị đã có (theo phiên trước): ST-Link/SWD, USB-UART, logic analyzer 8
kênh ~24 MHz, oscilloscope, hot-air/soldering, đồng hồ VOM, programmer SPI
flash. **Chưa có**: parallel NOR programmer + adapter cho TSOP32/PLCC32, JTAG
emulator cho ADSP/TI, logic analyzer ≥32 kênh.

| Phương án | Cần thêm | Chi phí ước tính | Rủi ro | Giá trị |
|---|---|---:|---|---|
| Passive boot/UART capture bằng LA/scope hiện có | que đo/pogo hoặc dây mảnh; có thể cần 32 kênh để decode đủ bus | ~0–500k VNĐ (probe) | Thấp nếu không chạm/ngắn mạch | Xác định chip đích, clock, CE/OE và chip nào đọc 39VF040; **không đủ** để dump toàn bộ nếu chỉ 8 kênh |
| Tìm software/firmware official CHS/ODM (DCP812/giống KAY610S) | PC/VM cô lập, thời gian liên hệ | 0–thấp | Rất thấp cho thiết bị; rủi ro malware nếu chạy installer lạ | Cao nếu có; hiện trang CHS public chỉ thấy firmware/software DCP680, không thấy DCP812/D703; cần liên hệ CHS/ODM |
| Đọc 39VF040 bằng parallel programmer + TSOP32/PLCC32 adapter | TL866II/T48 hoặc tương đương + adapter/clip | ~1–2.5 triệu VNĐ | Trung bình–cao nếu desolder; thấp hơn nếu donor/clip đúng | Cao: cho full 512 KiB D703 image; cần biết package thực tế |
| Mua donor board cùng model rồi đọc chip | board donor + adapter/programmer | ~0.5–2 triệu + adapter | Không rủi ro target; donor có thể khó tìm | Cao, thực tế nhất cho “không phá hoại target” |
| JTAG ADSP-21488 bằng ICE-1000/ICE-2000 | emulator + 14-pin header/pogo + package pinout | ~4–13 triệu VNĐ (emulator) + phụ kiện | Trung bình; có thể bị readout-protection; cần header | Cao nếu SHARC chứa firmware/limiter; không đọc được D703 |
| JTAG TMS320D703 | XDS tool tương thích + pinout + datasheet (chưa có) | Không xác định | Cao; thiếu tài liệu/tool | Thấp cho tới khi xác minh được debug support |
| DIY parallel reader (ESP32/STM32 + clip) | MCU board + clip + firmware đọc | ~100–500k | Trung bình–cao; cần 24+ GPIO và isolation | Trung bình; chỉ làm sau khi biết package và bus ownership |
| UART protocol readback | Không | 0 | Không | Thấp: handler MCU không có lệnh đọc firmware DSP; group 2/3/9 chỉ trả mailbox/status nhỏ, không phải code |

**Kết luận khả thi:** với thiết bị hiện có, chỉ passive capture/boot observation
là khả thi ngay; để có firmware DSP cần bổ sung parallel NOR reader hoặc JTAG
emulator. Vì 39VF040 là chip song song, programmer SPI hiện có **không dùng
được** cho nó. Phương án ít rủi ro nhất cho target là mua donor board và đọc
39VF040 từ donor; nếu phải đọc trên target, ưu tiên clip/adapter in-circuit
với nguồn tắt và kiểm tra xung đột bus trước khi hàn/desolder.

---

## 8. F=0/F=1 có thể ảnh hưởng phía DSP thế nào?

`VERIFIED_STATIC` + `OFFLINE_EMULATED`:
- F là byte 10 của frame `5A`; giá trị lấy từ `RAM[0x200001C1]`.
- Serializer đọc F hai lần và đưa vào XOR checksum; **không branch** theo F.
- Host live A1 thường gửi `F=0`; host có thể đặt `F=1` qua byte 10; bulk/preset
  resend gửi 36 record với `F=1`; startup/preset load gửi bulk 36 record.
- `F=0` không phải cổng chặn toàn cục: các thay đổi live A1 như r17/EQ và
  r31/polarity đã có tác dụng runtime; MCU path cho r17/r31/r35 giống hệt nhau.
- `F=1` làm checksum đổi XOR `0x01`; không thay đổi payload/record/block.

`HYPOTHESIS` về phía DSP (chưa có firmware DSP để xác nhận):
1. **Batch/session flag:** F=1 đánh dấu record thuộc lần nạp bảng/preset, F=0
   là single live update. DSP có thể buffer/commit theo session.
2. **Force/refresh flag:** F=1 buộc DSP tính lại/không bỏ qua nếu giá trị bị
   cache; F=0 có thể bị bỏ qua cho một số record nếu DSP so sánh bộ đệm.
3. **Không có ý nghĩa phía DSP:** F chỉ là metadata/echo của request; DSP bỏ
   qua hoàn toàn.
4. **Apply/commit flag cho record đặc biệt:** khó xảy ra nhưng chưa loại trừ;
   nếu đúng, r35 live F=0 có thể chỉ cập nhật shadow buffer, còn lúc boot F=1
   mới apply. Điều này không giải thích tại sao r17/r31 F=0 lại có tác dụng,
   nên cần DSP code hoặc wire capture mới kết luận được.

Không có cơ sở để nói F=1 chắc chắn sẽ làm r35 hoạt động; muốn kiểm tra cần
một thí nghiệm có kiểm soát trong tương lai (không thực hiện trong task này).

---

## 9. Xếp hạng giải thích cho việc r35 không có tác dụng quan sát được

Xếp hạng theo mức độ phù hợp với toàn bộ bằng chứng hiện có (không phải xác
suất định lượng):

1. **DSP không map r35 thành limiter đang hoạt động / limiter bị tắt hoặc không
   được implement trên firmware ZAC-009** — `HYPOTHESIS` mức cao.
   Cơ sở: DCP680 là nền ADAU1450 khác; schema/ý nghĩa r35 của DCP680 không
   được ZAC-009 kế thừa đương nhiên; chưa có firmware DSP để xác nhận.
2. **Limiter chỉ tác động trên một số kênh/đường tín hiệu, không phải H3 RCA
   pre-out đang đo** — `HYPOTHESIS` mức trung bình–cao.
   Cơ sở: bench dùng H1/H3 RCA, speaker outputs disconnected; limiter trong
   amplifier thường đặt ở output power hoặc trước/sau matrix khác. Chưa rõ
   H3 có đi qua block limiter không.
3. **Cần enable/activation/coupling khác; r35[6]=00, r35[7]=01 không đủ hoặc
   phải theo constraint của ZAC chứ không phải DCP680** — `HYPOTHESIS` mức
   trung bình.
   Cơ sở: DCP680 static cho thấy `Level >= +0x1E76` (default raw300) và r35
   writer 6 byte; nhưng đó là UI-side constraint của DCP680, không phải DSP
   acceptance. raw200/raw100 có thể ngoài vùng hợp lệ của ZAC.
4. **F=0 live vs F=1 boot/batch: r35 cần được commit/apply theo cách khác,
   nên live F=0 chỉ vào shadow/buffer** — `HYPOTHESIS` mức trung bình–thấp.
   Cơ sở: F chỉ là byte protocol, không branch ở MCU; các record khác chạy
   F=0; chưa có bằng chứng DSP dùng F làm cổng apply.
5. **Phương pháp quan sát chưa đủ nhạy** — `HYPOTHESIS` mức thấp–trung bình.
   Cơ sở: chỉ nghe chủ quan ở source 40/60/80%, test sine 1 kHz, không đo
   voltage; mức giảm vài dB hoặc attack/release ngắn có thể khó nhận ra.
   Attack/release `56`/`500` hiện chỉ là suy đoán từ DCP680, không phải số
   đo ZAC.
6. **Lỗi forwarding MCU (frame không tới DSP)** — **bị bác bỏ** bởi
   `VERIFIED_STATIC` + `OFFLINE_EMULATED`: frame r35 giống hệt r17/r31 và
   tới USART2 DR với 8 payload byte đúng. Chỉ còn khả năng lỗi vật lý
   PA2/USART2 hoặc DSP không nhận, nhưng không có bằng chứng hiện tại.
7. **EEPROM/persistence** — không phải nguyên nhân của kết quả nghe thấy ngay;
   `persisted_verified=false` chỉ ảnh hưởng khả năng giữ thay đổi sau reboot.

---

## 10. Khuyến nghị thứ tự hành động (không thực hiện trong task này)

1. **Giữ nguyên emulator và chạy regression trước mọi thay đổi firmware sau
   này**; không sửa firmware/chạy ghi cho tới khi có quyết định mới.
2. **Tìm firmware/software chính thức từ CHS/ODM theo đúng model KAY610S/
   ZAC-009**. Trang CHS công khai hiện chỉ liệt kê software/firmware DCP680;
   cần liên hệ trực tiếp CHS hoặc đơn vị ODM, yêu cầu DCP812/D703 package.
   Phân tích file trong VM cô lập; không chạy installer trên máy thật.
3. **Chụp lại ảnh cận board hoặc dùng continuity** để xác định:
   - package ADSP-21488 (100 hay 176-lead);
   - chân PA2/PA3 của STM32 đi tới UART pin của D703 hay SHARC;
   - 39VF040 nối CE/OE/WE/D0–D7 tới chip nào.
   Đây là bước rẻ nhất để biến giả thuyết trung tâm thành `VERIFIED_STATIC`.
4. **Passive capture bằng thiết bị hiện có:** LA/scope tại 39VF040 khi boot
   (CE/OE/WE + data + clock) hoặc tại UART đã xác định. Chỉ quan sát, không
   ghi/không inject; nếu cần decode đủ địa chỉ, mượn LA ≥32 kênh hoặc chỉ
   capture ở mức xác nhận chip select/clock trước.
5. **Phương án đọc firmware:** ưu tiên donor board + parallel programmer +
   adapter; nếu đọc target, dùng clip/nguồn tắt và kiểm tra bus trước, không
   desolder target nếu còn cách khác. Không dùng programmer SPI cho 39VF040.
6. **JTAG chỉ là bước sau:** nếu SHARC là chip chứa limiter, cân nhắc
   ICE-1000/ICE-2000 + header 14-pin; nếu D703, chưa có tài liệu/tool công
   khai nên không nên đầu tư trước khi xác minh support.
7. **Không lặp lại TEST-014/015 hoặc quét threshold/flag ngay.** Chỉ đề xuất
   thí nghiệm F=1/commit hoặc enable nếu được DSP-side evidence hỗ trợ và có
   backup/restore procedure được duyệt.

---

## 11. Tài liệu tham khảo

- Analog Devices, ADSP-21488 product page:
  <https://www.analog.com/en/products/adsp-21488.html>
- Analog Devices, ADSP-21483/21486/21487/21488/21489 datasheet:
  <https://www.analog.com/media/en/technical-documentation/data-sheets/adsp-21483_21486_21487_21488_21489.pdf>
- Analog Devices, ADSP-214xx Hardware Reference Manual:
  <https://www.analog.com/media/en/dsp-documentation/processor-manuals/ADSP-214xx_HRM_rev0.3.pdf>
- Microchip SST39VF040 datasheet:
  <https://ww1.microchip.com/downloads/aemDocuments/documents/MPD/ProductDocuments/DataSheets/SST39LF010-SST39LF020-SST39LF040-SST39VF010-SST39VF020-SST39VF040-Data-Sheet-DS20005023.pdf>
- CHS DCP812 (TMS320-703*1, PCM3168*2):
  <https://www.chschs.com/Product/detail/id/403.html>
- CHS ODM overview (DCP812 8-in/12-out):
  <https://www.chschs.com/Chs/single/cateid/69.html>
- CHS DCP680 product page (ADAU1450 reference only, not the ZAC-009 platform):
  <https://www.chschs.com/Product/detail/id/400.html>
- CHS software/firmware downloads (public page checked; currently shows DCP680
  items rather than a DCP812/D703 firmware package):
  <https://www.chschs.com/Support/slists/cateid/52.html>
  <https://www.chschs.com/Support/slists/cateid/53.html>
- TI TMS320C672x EMIF user guide (family-level analogy only; not proof for
  TMS320D703):
  <https://www.ti.com/lit/ug/spru711c/spru711c.pdf>
- TI PCM3168A datasheet:
  <https://www.ti.com/lit/ds/symlink/pcm3168a.pdf>

Nguồn nội bộ: `mcu-to-dsp-forwarding-deep-static.md`,
`mcu-to-dsp-track-b-dsp-forwarding.md`, `mcu-to-dsp-track-c-dsp-response-mode.md`,
`mcu-to-dsp-track-d-offline-emulation.md`, `startup-clock-dsp.md`,
`security-deliverables/firmware_report.md`, và các dump/checksum ở §2.
