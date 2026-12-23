# ZAC-009 (MLPH-EV1.03) — Startup, clock, baud, GPIO, reset, handshake STM32↔DSP

Chỉ đọc file local. Nguồn chính: `input/flash_64k.bin` (`97a5085c…b2386`),
`verified-run/evidence/listing.tsv` (`1deaab52…6819`), decompiled
`080000ec/08000120/08001410/080025dc/08005100/0800c1ec/08008cc4/08009ab8/08009da0/080098ec/08009c30`.
Mọi địa chỉ là VA Thumb (đã bỏ bit 0).

Quy ước: **verified (static)** / **unverified (data-based)** / **unverified (peer)**.

---

## 1. Kết luận ngắn

1. Ảnh `flash_64k.bin` chứa **2 chương trình**:
   * **Bootloader**: vector tại `0x08000000` (SP `0x20001088`, reset `0x08000121`),
     `boot_main` `0x08003BEC`.
   * **Application**: vector tại `0x08005000` (SP `0x20001E10`, reset `0x08005101`),
     `app_main` `0x0800C1EC`.
   Boot kiểm tra SP app (`0x08005000 & 0x2FFE0000 == 0x20000000`), nạp SP và nhảy
   `0x08005100` qua `0x08001410`. **verified (static)**.
2. **Clock cuối cùng = 72 MHz** cho cả boot và app:
   HSE 8 MHz → PLL ×9 = 72 MHz; `HPRE=/1`, `PPRE1=/2` (PCLK1=36 MHz), `PPRE2=/1`
   (PCLK2=72 MHz); FLASH latency = 2. Cấu hình nằm ở `08008C14` (app, gọi từ
   `08007FEC` ← `0800953A` trong app reset `08009508`) và bản sao `08001FE8` (boot,
   gọi từ `0800260E`). **verified (static)**.
3. **USART1 = USART2 = USART3 = 57600 8N1**, TX/RX bật, không parity, 1 stop, không flow
   control; NVIC bật IRQ 37/38/39. `cfg[0]=0xE100=57600`; BRR được tính bởi
   `08009DA0` (công thức `USARTDIV = fPCLK/(16·baud)`):
   * USART1 (`0x40013800`, APB2 72 MHz): **BRR = 0x04E2** (78.125 → mantissa 78, frac 2)
   * USART2 (`0x40004400`, **APB1 36 MHz**): **BRR = 0x0271** (39.0625 → 39, frac 1)
   * USART3 (`0x40004800`, APB1 36 MHz): **BRR = 0x0271** (39.0625 → 39, frac 1)
   **verified (static)**. (Đã sửa lại theo audit: bản cũ ghi USART2 APB2/0x04E2 là sai;
   `08009DA0` chỉ chọn PCLK2 cho base `0x40013800`, còn USART2/3 lấy PCLK1. Xem
   `baud-usart2-audit.md`, `baud_calc.py --check`.)
4. **GPIO chính** (theo `08008CC4`, `08006780`, `0800683C`, `08009AB8`):
   PA9/PA10 = USART1 TX/RX; PA2/PA3 = USART2 TX/RX; PB10/PB11 = USART3 TX/RX;
   PB6/PB7 = I²C bit-bang open-drain (SCL/SDA); PB9 = output mode-2 (set ở
   `0800A102`, clear ở các mode khác); PB8 = input pull-down (đọc ở main loop
   `0800C324` → chuyển mode 2); PB1 = input pull-down; PA15 = input (đọc lúc restore,
   `08006E82`); PA5/PA6/PA7/PA8/PB0/PB2/PB4/PB5/PB10/PC14/PC15 = output push-pull
   (một số open-drain); **PA11/PA12 không được cấu hình GPIO tường minh** trong
   firmware (USB nội bộ); **PA13/PA14 giữ mặc định SWD/JTAG**.
   **verified (static)** cho mask/config nibble; ý nghĩa chức năng của từng output
   (trừ USART/I²C/USB) **unverified**.
5. **Startup app** (`08008CC4` gọi từ `0800C1FE`): bật clock ngoại vi (AHB/APB),
   cấu hình GPIO, khởi tạo I²C/EEPROM, khởi tạo USART, **restore settings từ EEPROM**
   (`08006BC4`: đọc `0x390` 24B → G0/G1/G2, `0x355` 50B, tên preset, Bank04),
   rồi **handshake với DSP**: gửi lặp frame USART2 `group 4 block 0 record 0x1F`
   (r31 của H1) mỗi ~10ms cho tới khi nhận frame DSP `7F 7F 7F … 5A`
   (cờ `0x200001C0` = 1); quá ~3500 tick TIM2 (5 lần) mà không có → toggle GPIO,
   nhảy bootloader `0x08004C00` + SYSRESETREQ. **verified (static)**.
6. **Reset**: boot `080025DC` và app-reset `08009508` đều là chuỗi kiểu
   `SystemInit`: `RCC_CR|=HSION`, xoá `RCC_CFGR`, `RCC_CR` clear HSEON/CSSON/PLLON/HSEBYP,
   `RCC_CFGR` clear PLL config, `RCC_CIR=0x9F0000` (clear cờ), `RCC_CFGR` nạp lại.
   **Không có instruction nào đọc `RCC_CSR` (0x40021024)** để lấy reset flags.
   **verified (static)** (không có ref 0x40021024 trong listing).

---

## 2. Vector table & thứ tự boot

| Vector | Boot (`0x08000000`) | App (`0x08005000`) |
|---|---|---|
| SP | `0x20001088` | `0x20001E10` |
| Reset | `0x08000121` (`08000120`) | `0x08005101` (`08005100`) |
| NMI | `0x0800174B` | `0x080079C9` |
| HardFault | `0x08001549` | `0x0800677F` |
| MemManage | `0x08001749` | `0x080073F5` |
| BusFault | `0x080006E1` | `0x0800596D` |
| UsageFault | `0x08002F29` | `0x0800A171` |

Boot → app:

```
080000EC boot_crt_start (SP load, scatter init via 080005F0)
08000120 boot_reset: BLX 080025DC (SystemInit) ; BX 080000EC
08003BEC boot_main (…, 08003C6C kiểm tra state → 08001410)
08001410 boot_jump_to_application:
    disable mọi IRQ (NVIC->ICER 0xE000E180, 0..0x2A)
    SP_app = *(u32*)0x08005000
    if (SP_app & 0x2FFE0000) != 0x20000000 -> return
    reset_vec = *(u32*)0x08005004 (0x08005101)
    *(u32*)0x20000020 = reset_vec ; *(u32*)0x2000001C = reset_vec
    r0 = SP_app (0x20001E10) ; BL 08000112 (set MSP) ; BX reset_vec (0x08005100)
08005100 app_vector_1: BLX 08009508 (SystemInit+clock) ; BX 080050EC
080050EC: SP = *(0x080050FC)=0x20001E10 ; BL 0800569C (C++ init) ; BX 0x0800C1EC
0800C1EC app_main:
    08007A44(0x08000000, 0x5000) -> SCB->VTOR = 0x08005000
    cpsie i
    08006700 (chip UID + CRC init)
    08008CC4 (full init + restore + handshake)
    loop: 080097A4 (USB) ; 0800AAA4 (USART1) ; timers/counters ...
```

**verified (static)** (listing + `verified-run/function_map.csv`).

---

## 3. Clock tree (RCC @ `0x40021000`)

### 3.1 Chuỗi khởi tạo (giống nhau ở `08008C14` app và `08001FE8` boot)

| Bước | Thao tác | Reg/value | Ý nghĩa | Tin cậy |
|---:|---|---|---|---|
| 1 | `RCC_CR |= 0x10000` | CR bit16 | HSEON | verified |
| 2 | poll `CR & 0x20000` tối đa `0x500` vòng | HSERDY | chờ HSE 8 MHz | verified |
| 3 | nếu HSE fail → return (dùng HSI 8 MHz) | | | verified |
| 4 | `FLASH_ACR (0x40022000)`: `|=0x10`, `&=~3`, `|=2` | latency=2, PRFTBE=1 | 48–72 MHz | verified |
| 5 | `RCC_CFGR |= 0x400` | PPRE1 = `/2` | PCLK1=36 MHz | verified |
| 6 | `RCC_CFGR &= ~0x3F0000; |= 0x1D0000` | PLLSRC=1 (HSE), PLLMUL=7 (×9), PLLXTPRE=0 | 8×9=72 MHz | verified |
| 7 | `RCC_CR |= 0x01000000`; poll `CR bit25` (PLLRDY) | PLLON | | verified |
| 8 | `CFGR &= ~3; |=2`; poll `SWS==2` | SW=PLL | SYSCLK=72 MHz | verified |
| — | `HPRE` (bits 7:4) = 0 | | HCLK = 72 MHz | verified |
| — | `PPRE2` (bits 13:11) = 0 | | PCLK2 = 72 MHz | verified |
| — | `PPRE1` (bits 10:8) = 4 (`0x400`) | | PCLK1 = 36 MHz | verified |

Reset/SystemInit (`080025DC` boot, `08009508` app):
`CR|=1 (HSION)`; `CFGR &= 0xF8FF0000`; `CR &= 0xFEF6FFFF`; `CR &= ~0x40000`;
`CFGR &= ~0x7F0000`; `CIR (0x40021008) = 0x9F0000`; (app: `BL 08007FEC` → clock 72 MHz;
boot: `BL 08001FE8` → clock 72 MHz); `SCB->VTOR = 0x08000000`. **verified (static)**.

### 3.2 Bus clock enable (`08008CC4`)

| Reg | Giá trị | Bit bật |
|---|---|---|
| `RCC_APB2ENR` (`0x40021018`) | `0x3D`, rồi `0x4000` | AFIO(0), IOPA(2), IOPB(3), IOPC(4), IOPD(5), USART1(14) |
| `RCC_APB1ENR` (`0x4002101C`) | `0x20000`, `0x40000`, `1` | USART2(17), USART3(18), TIM2(0) |
| `AFIO_MAPR` (`0x40010004`) | `0x00300200` (set bit) | bit9 + bits20/21 (TIM2/ADC remap; theo thanh ghi F1) |

**verified (static)** cho giá trị ghi; tên bit theo STM32F10x.

---

## 4. USART1/2/3 — cấu hình & baud

Nguồn: `08009AB8` (`app_init_usarts`), `08009DA0` (áp cấu hình + tính BRR),
`08009D6A` (bật RXNEIE), `08009D04` (bật UE).

### 4.1 Struct cấu hình (stack tại `08009B2C…`)

| Offset | Giá trị | Ý nghĩa |
|---:|---:|---|
| +0 | `0x0000E100` (57600) | baud rate |
| +4 | 0 | CR1 bits (không dùng) |
| +6 | 0 | CR2 STOP = 00 (1 stop bit) |
| +8 | 0 | CR1 bits |
| +0xA | `0x000C` | CR1 TE(3)|RE(2) = 1 |
| +0xC | 0 | CR3 (không flow control) |

`08009DA0` ghi `CR2 = (old & 0xCFFF) | cfg[6]`, `CR1 = (old & 0xE9F3) | cfg[4] | cfg[8] | cfg[0xA]`,
`CR3 = (old & 0xFCFF) | cfg[0xC]`, rồi tính `BRR`.

### 4.2 Công thức BRR (từ `08009DA0`)

```
if (CR1 bit15 == 0):  r0 = (25 * fPCLK) / (4 * baud)   (= 6.25 * fPCLK / baud)
else:                 r0 = (25 * fPCLK) / (2 * baud)   (OVER8)
r0 = round(r0)  ; mantissa = r0 / 100 ; rem = r0 % 100
BRR = (mantissa << 4) | ((rem * 16 + 50) / 100 & 0xF)   [bit15=0]
fPCLK = 72 MHz nếu base == USART1 (0x40013800), còn lại 36 MHz (APB1)
```
(Kiểm chứng: 72e6/(16·57600)=78.125 → 0x04E2; 36e6/(16·57600)=39.0625 → 0x0271.)
**verified (static)**.

### 4.3 Baud thực (để cấu hình decoder)

| USART | Base | PCLK | Baud | BRR | Ghi chú |
|---|---|---|---:|---|---|
| USART1 (panel) | `0x40013800` | 72 MHz | 57600 | `0x04E2` | PA9 TX / PA10 RX |
| USART2 (DSP) | `0x40004400` | 36 MHz (APB1) | 57600 | `0x0271` | PA2 TX / PA3 RX |
| USART3 | `0x40004800` | 36 MHz | 57600 | `0x0271` | PB10 TX / PB11 RX |

IRQ: `0x25=37` USART1 (`08009C04`), `0x26=38` USART2 (`08009C30`), `0x27=39` USART3
(`08009CD8`) — đăng ký qua `080079CC` (`local_30=0x25/0x26/0x27`). RXNEIE bật bằng
`08009D6A(base, 0x525, 1)` (bit5 CR1). **verified (static)**.

---

## 5. GPIO (đầy đủ theo init)

Helper `0800658C(base, struct{mask u16, byte2, byte3})`: gán nibble cấu hình 4 bit cho
từng pin trong `mask` của `GPIOx_CRL` (`+0`) và `GPIOx_CRH` (`+4`); nếu `byte3==0x28` →
ghi `BRR` (`+0x14`) (kéo xuống), nếu `byte3==0x48` → ghi `BSRR` (`+0x10`) (kéo lên).
Nibble ví dụ: `2`=output PP 2 MHz (MODE=10,CNF=00), `8`=input pull-up/down,
`5`=output open-drain 10 MHz, `9`=AF PP 10 MHz.

| Pin | Cấu hình | Nơi | Chức năng |
|---|---|---|---|
| PA2 | nibble 9 (AF PP 10MHz) | `08009AF4–08009B18` | USART2_TX (`0x40004400`) |
| PA3 | pull-up (`0x48`) | `08009AD6–08009AE0` | USART2_RX |
| PA9 | nibble 9 | `08009AF4–08009B0A` | USART1_TX |
| PA10 | pull-up (`0x48`) | `08009ACC–08009AD6` | USART1_RX |
| PB10 | nibble 9 (init USART3) | `08009B1C–08009B2A` | USART3_TX |
| PB11 | pull-up (`0x48`) | `08009AE4–08009AF2` | USART3_RX |
| PB6, PB7 | nibble 5 (open-drain out 10MHz) | `0800683C–08006870` | I²C bit-bang (SCL/SDA; dùng BSRR/BRR bit `0x40`/`0x80`) |
| PB9 | nibble 2 (out PP 2MHz) | `08008DDA–08008DF0` | mode 2 set (`0800A102`), mode khác clear; **chỉ mode 2 = 1** |
| PB8 | pull-down (`0x28`) | `08008E0C–08008E20` | đọc ở main loop `0800C324` → mode 2; input |
| PB1 | pull-down (`0x28`) | `08008E40–08008E50` | input |
| PB2, PB4 | nibble 2 | `08008D04–08008D30` | output (reset); PB4 set lại ở `08008E70` |
| PB5 | nibble 2 | `08008E22–08008E3E` | output (reset) |
| PB0 | nibble 5 (open-drain) | `0800679C–080067A4` | output open-drain |
| PA5, PA6 | nibble 2 | `08008D74–08008DE0` | output (PA5 set sau delay) |
| PA7 | nibble 5 (open-drain) | `08006780–0800679C` | output open-drain |
| PA8 | nibble 2 | `08008D52–08008D70` | output (reset) |
| PA15 | input (mặc định) | đọc `08006E82` (`GPIOA bit 0x8000`) | chọn nhánh restore EEPROM |
| PC14 | nibble 2 | `08008D32–08008D4E` | output (reset) |
| PC15 | nibble 2 | `08008DEE–08008E0A` | output (reset) |
| PA11/PA12 | không cấu hình tường minh | — | USB D-/D+ (internal PHY) |
| PA13/PA14 | mặc định | — | SWDIO/SWCLK (không đổi) |

**verified (static)** cho vị trí/giá trị mask; chức năng suy luận từ ngoại vi/tên
("mode 2 PB9", "PB8 input") là **unverified** trừ USART/I²C/USB (khớp ngoại vi).

---

## 6. Startup loading (EEPROM → RAM)

Thứ tự trong `08006BC4` (`app_restore_settings`, gọi từ `08008E78`):

1. Đọc marker EEPROM `0x0001` = `0xBA`, `0x0002` = `0xBB`, `0x0003` = `0xBC`
   (`08006A10`). Nếu **không đủ cả 3** → factory default:
   * ghi `0x80 + slot*0x10` = 15 byte tên (slot 0..6),
   * `080073F8(2, slot)` khởi tạo Bank04 slot,
   * `G0[0]=4`; `G0[2]=1`; `G1[6]=1`; `G1[0:2]=0x3C`; `G1[2]=0x19`; `G1[5]=0x32`;
     `G2 = 06 0C 0F 12 16 17 00 00`;
   * ghi EEPROM `0x390` 24B (G0+G1+G2), `0x11..0x18`, `0x40/0x54` (2×0x14), `0x10`,
     `0x320/0x321/0x322/0x323`, `0x324/0x326/0x353`, `0x334` (6B), `0x355` 50B (=0),
     marker `0xBA/BB/BC`.
2. Nếu marker hợp lệ (hoặc sau factory) → **load**:
   * `0x355` 50B → `0x200019A6`
   * `0x80 + slot*0x10` 15B → `0x20001936 + slot*0x10` (tên 7 slot)
   * `0x390` 24B → `0x200019D8` (G0/G1/G2)
   * `0x11..0x19` → `0x20000224…`; `0x40 + i*0x14` 2×20B → `0x2000024C…`;
     `0x320..0x323` → `0x2000022B..2E`; `0x324/0x326/0x353/0x334`; `0x3B0` 1B →
     `0x200001B8`
3. `G0[2] = 1` (PA15 check, `08006E82–08006E90` / `08006F6C`); `G1[6] = 1`
   (`08006F5C`); `0x2000023A = 0xFFFF`; `080073F8(1, 0)` load Bank04 slot 0; đọc lại
   `0x4000..`? (một số trường), rồi `0800A0C0(mode)` (`08008F2C`) và `08006BC0`.

Sau đó `08008CC4` gọi **handshake** (§7) rồi mới vòng main.

**verified (static)** (thứ tự/địa chỉ); nội dung EEPROM thực tế **unverified** (không có dump).

---

## 7. Handshake STM32 ↔ DSP (USART2)

### 7.1 Cấu trúc frame USART2

**MCU → DSP** (`080098EC`, 24 byte; TX bằng `08009A4C` @ `0x40004400`):

```
5A 5A 5A EE | 51 01 03 <grp> <p2> <p3> <flag> 08 <d0..d7> <p2> <p3> <xor> AA
```
* `flag` = `*(u8*)0x200001C1` (gate: 0/1; set bởi caller)
* `xor` = XOR các byte từ index 4 tới 21 (gồm `51 01 03 grp p2 p3 flag 08 d0..d7 p2 p3`;
  do `p2,p3` xuất hiện 2 lần nên triệt tiêu).
* Group 1, 2, 3: **return ngay** (`080098FC–08009906`, không TX).
* Group 4: `d0..d7 = *(u8*)(0x20000DA6 + p2*0x128 + p3*8 + i)` (Bank04 block/record).
* Group 9: `d = *(u8*)(0x200019D8 + p3*8 + i)` (p3=0 G0, 1 G1, 2 G2);
  nếu `p3==1 && G1[6]==0 && i==0` → `d0 = 0`.
* Group khác (0, >9): gửi 8 byte 0; nếu `p3==0 && group...` có ghi `0x200001D7=G0[0]`.
* Sau mỗi byte chờ `SR bit 0x40` (TC) (`08009D1C`), rồi `0800618A` (delay nhỏ).
**verified (static)**.

**DSP → MCU** (`08009C30` USART2 IRQ):

```
7F 7F 7F | <17 byte payload> (byte 16 == 0x5A)
```
* Sync: 3 lần `0x7F` liên tiếp (`08009CAE–08009CBE`; state `0x200001BD` đếm tới 3 →
  state[0]=1 `0x200001BC`, index `0x200001BE`=0).
* Gom 17 byte vào `0x200007EA + idx` (`08009C5E`); khi `idx >= 0x11` (`08009C66`):
  * `payload[14]` (`0x200007F8`) → `0x20000802`
  * `payload[15]` (`0x200007F9`) → `0x20000803`; so sánh với `state[6]`; nếu khác:
    lưu, reset timeout `0x200001C4`; **nếu (`payload[15] & 0x30`) != 0 → `G0[2] |= 2`
    else `G0[2] &= ~2`** (`08009C82–08009C9A`).
  * `payload[16]` (`0x200007FA`) → `0x20000804`; **nếu == `0x5A` → `0x200001BF=1`,
    `0x200001C0=1`** (peer-ready) (`08009CA0–08009CA6`).
* Không có ACK/retry ở MCU; chỉ cờ ready `0x200001C0` (đọc bởi startup loop) và
  status byte `0x20000803` (USB A2/09/52? xem `08008604` đọc `0x20000802`).
**verified (static)** cho parser; ý nghĩa 14 byte đầu của payload **unverified (peer)**.

### 7.2 Handshake lúc boot (`08008CC4`, `08008E82–08008F40`)

```
loop (tối đa 5 chu kỳ):
  *0x2000002C = 0                      ; counter TIM2
  *0x200001C0 = 0                      ; peer_ready = 0
  send 080098EC(4, 0, 0x1F)            ; Bank04 block0 record 31 (r31 H1) = 8B
  delay(10)
  if (*0x2000002C > 0xDAC /*3500*/):
      reset GPIOC 0x4000; delay(300); set GPIOC 0x4000
      reset GPIOB 0x10;   delay(300); set GPIOB 0x10
      (*0x2000002E)++ ; if < 5 -> lặp lại
      *0x20000018 = 1 ; 0800907C(0x08004C00-4?) ; AIRCR = 0x05FA0004 (SYSRESETREQ)
  else if (*0x200001C0 == 0):
      lặp lại (gửi lại frame r31)
  else (peer_ready):
      delay(200) ; delay(10)
      set GPIOC 0x8000 (PC15=1)
      0800A0C0(G0[0])
      08006BC0
      reset GPIOA 0x40 ; ...
```
* `0x2000002C` (u16) được tăng trong TIM2 IRQ `08009558` (`app_vector_44`), tối đa
  `0xEA60`; handshake dùng ngưỡng `0xDAC` (3500).
* Frame gửi lặp là **r31 của H1** (`0x58 02 00 00 00 00 00 06`), group 4 → đây là
  frame mà mọi lần boot đều phát; nó cũng là frame xuất hiện trong ví dụ decoder.
* `0800907C` / `0x08004C00`: hàm/địa chỉ trong **boot** (0x08004C00 là code boot), được
  nạp vào `0x20000014/18` trước khi reset (cơ chế "reset vào bootloader"). Chi tiết
  bên trong boot không phân tích ở đây.

**verified (static)** cho trình tự; việc DSP thực sự trả lời gì/bao lâu **unverified (peer)**
— cần capture USART2 (dùng `usart2-decoder/`).

### 7.3 Resend/thông báo sau boot

* Main loop `0800C2AA–0800C304`: mỗi vòng tăng `0x200001F6`; nếu `>3` và `0x200001F6`?
  → gọi `080098EC(0x200001E4, 0x200001E5, 0x200001E6)` (gửi lại tham số vừa đổi) và
  reset; `0x200001E4/E5/E6` do handler A1/A2 ghi.
* `08007370` (select preset) gọi `080089E0`: bulk gửi toàn bộ Bank04 (10 block × 36
  record, loop group 4) kèm pulse gate `G1[6]` và group 9.

---

## 8. Điểm chưa xác minh

* Reset flags (IWDG/SW/POR) — firmware **không đọc** `RCC_CSR`; không suy ra được
  nguồn reset từ firmware.
* Ý nghĩa 14 byte đầu frame DSP (`7F 7F 7F …`), timing ACK, nội dung status
  `payload[15]` — **unverified (peer)**; cần capture USART2 và/hoặc firmware DSP.
* Chức năng của PA5/PA6/PA7/PA8/PB0/PB1/PB2/PB4/PB5/PC14/PC15/PB8/PB9: chỉ xác định
  là GPIO output/input; tên chức năng **unverified**.
* Giá trị `AFIO_MAPR=0x00300200` — đã trích nguyên giá trị; diễn giải bit theo
  datasheet F1 chưa đối chiếu bản PDF (không có trong workspace).

Script: `start_vectors.py`, `u1_handler_dump.py`; bảng BRR có thể kiểm lại bằng
`u2dec.py` (mặc định `--baud 57600`).
