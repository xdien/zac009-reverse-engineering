# ZAC-009 (MLPH-EV1.03) — Shared static reference index

**Status:** machine-generated, shared baseline for Catalogue A and Catalogue B.
Do not edit by hand; regenerate with:

```
python3 python-zac009/tools/build_reference_index.py --emit
python3 python-zac009/tools/build_reference_index.py --check   # drift check
```

Static analysis only: no hardware was connected, no USB/UART/HID command
was sent, no EEPROM/flash was written. Every table below is derived from
the pinned artefacts in the next section. A failed assertion makes the
generator exit non-zero, so both catalogues share exactly this baseline.

**Citation IDs:** `P-01..P-04` (provenance), `F-<entry>` (function),
`PA-<addr>` / `P-<base>` (peripheral access / base), `V-<index>` (vector),
`CH-<n>` (FUN_08007d78 channel), `U3-01..U3-09` (USART3 RX chain),
`C-01..C-05` (brief corrections / closures), `E-<nnnn>` (call edge).

## 0. Pinned inputs and generator outputs

| ref | input | sha256 | size |
|---|---|---|---|
| P-01 | verified-run/evidence/listing.tsv | 1deaab52a0a4216a66aa8f60d0e21c4063084e680429b2758cc53d6fd53a6819 | 15705 rows |
| P-02 | verified-run/input/flash_64k.bin | 97a5085c2266c5662e2079731440930fd150f8213fad218578b5ded06b4b2386 | 65536 bytes |
| P-03 | verified-run/evidence/ghidra_functions.csv | 3745a371947b1cc2b48bef0a1857261e60a16172df11ba3902f7b1a425c23297 | 341 functions |
| P-04 | verified-run/evidence/decompiled/*.c | 25f1e0d249f2f27a2a7fa70be426b7c8131427affcd999c939bd531e3105b332 | 341 files |

Generated outputs (all in `python-zac009/docs/`):

| file | rows | content |
|---|---|---|
| reference-index.md | - | this document |
| reference-index-functions.csv | 341 | address -> function -> callers -> callees -> peripheral bases |
| reference-index-call-edges.csv | 1288 | call-site level edges and pointer/callback references |
| reference-index-peripherals.csv | 52 | peripheral base -> addressed access -> functions |
| reference-index-vectors.csv | 59 | boot table @0x08000000 vs live app VTOR table @0x08005000 |
| reference-index-fun-08007d78-channels.csv | 3 | channel-ID / caller map of FUN_08007d78 |
| reference-index-manifest.json | - | machine-readable pins, counts and assertion list |

Addresses are VAs (Thumb bit stripped for function entries; raw vector words
are shown as stored in flash). `function` = entry address from
`ghidra_functions.csv` / the listing. `direct caller` = a `bl` or tail `b.w`
whose `references` cell points at the callee entry with `UNCONDITIONAL_CALL`.
`142` listing rows have an empty `function` cell and fall outside every Ghidra
function range (addresses 080013d4-08009284); they are labelled `UNASSIGNED` where they
appear in peripheral/edge tables and are not part of the 341-function index.

## 1. Peripheral bases

Peripheral blocks used by the image, with access counts derived from the
listing `references` column. Full per-address detail is in
`reference-index-peripherals.csv` (`PA-*` rows).

| P-id | category | peripheral | base | end | accessed addrs | kinds | functions | refs | note |
|---|---|---|---|---|---|---|---|---|---|
| P-1ffff7e8 | system-memory | SYSTEM_UID | 0x1ffff7e8 | 0x1ffff7f3 | 3 | READ | 5 | 15 | STM32F1 96-bit unique device ID (words 0x1FFFF7E8/EC/F0) |
| P-40000000 | peripheral | TIM2 | 0x40000000 | 0x400003ff | 1 | PARAM | 4 | 12 |  |
| P-40004400 | peripheral | USART2 | 0x40004400 | 0x400047ff | 1 | PARAM | 6 | 14 |  |
| P-40004800 | peripheral | USART3 | 0x40004800 | 0x40004bff | 1 | PARAM | 3 | 7 |  |
| P-40005000 | peripheral | USB_FS_BASE_LITERAL | 0x40005000 | 0x400050ff | 1 | PARAM | 1 | 1 | base literal used with +0xC00 -> USB_FS register block 0x40005C00 (sites 08009322 / 0800933c) |
| P-40005c00 | peripheral | USB_FS | 0x40005c00 | 0x40005fff | 6 | DATA,PARAM,READ,WRITE | 45 | 154 |  |
| P-40006000 | peripheral | USB_PMA | 0x40006000 | 0x400063ff | 5 | DATA | 20 | 35 |  |
| P-40010000 | peripheral | AFIO | 0x40010000 | 0x400103ff | 2 | READ,WRITE | 2 | 12 |  |
| P-40010400 | peripheral | EXTI | 0x40010400 | 0x400107ff | 2 | READ,WRITE | 4 | 6 |  |
| P-40010800 | peripheral | GPIOA | 0x40010800 | 0x40010bff | 1 | PARAM | 13 | 29 |  |
| P-40010c00 | peripheral | GPIOB | 0x40010c00 | 0x40010fff | 4 | PARAM,READ,WRITE | 17 | 76 |  |
| P-40011000 | peripheral | GPIOC | 0x40011000 | 0x400113ff | 1 | PARAM | 10 | 24 |  |
| P-40013800 | peripheral | USART1 | 0x40013800 | 0x40013bff | 1 | PARAM | 8 | 18 |  |
| P-40020000 | peripheral | DMA1 | 0x40020000 | 0x400203ff | 1 | WRITE | 2 | 2 |  |
| P-40020400 | peripheral | DMA2 | 0x40020400 | 0x400207ff | 1 | WRITE | 2 | 2 |  |
| P-40021000 | peripheral | RCC | 0x40021000 | 0x400213ff | 5 | DATA,PARAM,READ,WRITE | 10 | 98 |  |
| P-40022000 | peripheral | FLASH | 0x40022000 | 0x400223ff | 6 | DATA,READ,WRITE | 15 | 57 |  |
| P-42000000 | bitband-alias | RCC_BITBAND_ALIAS | 0x42000000 | 0x43ffffff | 1 | WRITE | 2 | 2 | bit-band alias -> 0x40021004 (RCC_CFGR) bit 22 = USBPRE |
| P-e000e000 | peripheral | SCS | 0xe000e000 | 0xe000e00f | 1 | DATA | 2 | 2 |  |
| P-e000e010 | peripheral | SysTick | 0xe000e010 | 0xe000e01f | 3 | READ,WRITE | 6 | 25 |  |
| P-e000e100 | peripheral | NVIC | 0xe000e100 | 0xe000e4ef | 3 | DATA,WRITE | 3 | 7 |  |
| P-e000ed00 | peripheral | SCB | 0xe000ed00 | 0xe000ed8f | 2 | DATA,READ,WRITE | 11 | 16 |  |

Key base facts (VERIFIED_STATIC):

- USART1 `0x40013800`, USART2 `0x40004400`, USART3 `0x40004800`.
- TIM2 `0x40000000`; SysTick `0xE000E010` (CTRL/LOAD/VAL), NVIC `0xE000E100`
  (ISER) and `0xE000E400` (IP), SCB `0xE000ED00` (VTOR at `0xE000ED08`).
- EXTI `0x40010400`: only `0x40010400` (IMR) is read and only `0x40010414`
  (PR) is read/written; no write touches IMR/RTSR/FTSR/SWIER (see C-04).
- `0x40005000` is a base literal used with `+0xC00` -> USB_FS register
  block `0x40005C00` (sites `08009322`/`0800933c`); USB PMA is `0x40006000`.
- `0x424200D8` is an STM32F1 peripheral bit-band alias of `RCC_CFGR`
  (`0x40021004`) bit 22 (USBPRE): reached directly from literal
  `0x08007d74`, and as base literal `0x42420000` + `0xD8` from `0x08001ba0`
  (effective address in both boot and app is `0x424200D8`).

### 1.1 Peripheral access detail (key blocks)

| PA-id | peripheral | address | offset | kinds | functions (entry) |
|---|---|---|---|---|---|
| PA-40000000 | TIM2 | 0x40000000 | 0x0 | PARAM | 0800262c, 08002744, 08009558, 08009744 |
| PA-40004400 | USART2 | 0x40004400 | 0x0 | PARAM | 08002a18, 08002a3c, 08002b58, 08009a4c, 08009ab8, 08009c30 |
| PA-40004800 | USART3 | 0x40004800 | 0x0 | PARAM | 08009a90, 08009ab8, 08009cd8 |
| PA-40005000 | USB_FS_BASE_LITERAL | 0x40005000 | 0x0 | PARAM | 080092b4 |
| PA-40005c00 | USB_FS | 0x40005c00 | 0x0 | DATA,READ,WRITE | 0800089c, 080008c4, 08000cb4, 08001374, 08001e40, 08001ee8, 08001f78, 08001fa8, 08002288, 080024e0, 08002dc4, 08005b80, 08005ba8, 08005f94, 080066e8, 08008a60, 08008b0c, 08008ba0, 08008bd0, 08009134, 080092b4, 080093cc, 08009f00 |
| PA-40005c3c | USB_FS | 0x40005c3c | 0x3c | READ,WRITE | 08002dc4, 08009f00 |
| PA-40005c40 | USB_FS | 0x40005c40 | 0x40 | DATA,PARAM,READ,WRITE | 08001d20, 08001d9c, 080025b0, 08007e78, 08007efc, 080094ac |
| PA-40005c44 | USB_FS | 0x40005c44 | 0x44 | READ,WRITE | 08002dc4, 08009f00 |
| PA-40005c4c | USB_FS | 0x40005c4c | 0x4c | WRITE | 08001e40, 08008a60 |
| PA-40005c50 | USB_FS | 0x40005c50 | 0x50 | READ | 08000b5c, 08000c10, 08001338, 08001358, 080018fc, 08001ea8, 08001f5c, 0800216c, 08005e3c, 08005ef4, 080066ac, 080066cc, 08007a74, 08008ac8, 08008b84, 08009008 |
| PA-40006000 | USB_PMA | 0x40006000 | 0x0 | DATA | 08001358, 08001a18, 0800216c, 08002f2c, 08005e3c, 08005ef4, 080066ac, 080066cc, 08007a74, 08007ba0, 08008ac8, 08008b84, 08009008, 0800a174 |
| PA-40006001 | USB_PMA | 0x40006001 | 0x1 | DATA | 0800216c, 08009008 |
| PA-40006004 | USB_PMA | 0x40006004 | 0x4 | DATA | 08000b5c, 08000c10, 080018fc, 08001a18, 08001f5c, 0800216c, 08002f2c, 08007ba0, 08009008, 0800a174 |
| PA-40006008 | USB_PMA | 0x40006008 | 0x8 | DATA | 08001338, 0800216c, 08009008 |
| PA-4000600c | USB_PMA | 0x4000600c | 0xc | DATA | 08001ea8, 0800216c, 08009008 |
| PA-40010004 | AFIO | 0x40010004 | 0x4 | READ,WRITE | 080012c0, 08006634 |
| PA-4001001c | AFIO | 0x4001001c | 0x1c | READ,WRITE | 080012c0, 08006634 |
| PA-40010400 | EXTI | 0x40010400 | 0x0 | READ | 080010e4, 08006434 |
| PA-40010414 | EXTI | 0x40010414 | 0x14 | READ,WRITE | 080010a8, 080010e4, 08006428, 08006434 |
| PA-40010800 | GPIOA | 0x40010800 | 0x0 | PARAM | 08000f40, 08001aac, 08002090, 08002a3c, 08002d4c, 0800628c, 08006780, 08006bc4, 08007c58, 08008cc4, 0800982c, 08009ab8, 08009e88 |
| PA-40010c00 | GPIOB | 0x40010c00 | 0x0 | PARAM | 08002090, 08002f58, 08006780, 0800683c, 0800720c, 08008cc4, 08009558, 08009ab8, 0800a0c0, 0800c1ec |
| PA-40010c08 | GPIOB | 0x40010c08 | 0x8 | PARAM,READ | 08006a28, 08006aa4, 08006b08 |
| PA-40010c10 | GPIOB | 0x40010c10 | 0x10 | PARAM,WRITE | 080067b4, 08006878, 08006a28, 08006a68, 08006aa4, 08006adc, 08006b08 |
| PA-40010c14 | GPIOB | 0x40010c14 | 0x14 | PARAM,WRITE | 080067b4, 08006878, 08006a28, 08006a68, 08006aa4, 08006adc, 08006b08 |
| PA-40011000 | GPIOC | 0x40011000 | 0x0 | PARAM | 08000ed0, 08000fd0, 0800103c, 08001474, 08001498, 080061e0, 08006320, 0800638c, 08008cc4, 0800c1ec |
| PA-40013800 | USART1 | 0x40013800 | 0x0 | PARAM | 080029f8, 08002a3c, 08002b2c, 08009a04, 08009a24, 08009a70, 08009ab8, 08009c04 |
| PA-40020004 | DMA1 | 0x40020004 | 0x4 | WRITE | 08000b3c, 08005e1c |
| PA-40020404 | DMA2 | 0x40020404 | 0x4 | WRITE | 08000b3c, 08005e1c |
| PA-40021000 | RCC | 0x40021000 | 0x0 | DATA,PARAM,READ,WRITE | 08001fe8, 080025dc, 08008c14, 08009508 |
| PA-40021004 | RCC | 0x40021004 | 0x4 | READ,WRITE | 08001b08, 08001fe8, 080025dc, 08007cc0, 08008c14, 08009508 |
| PA-40021008 | RCC | 0x40021008 | 0x8 | WRITE | 080025dc, 08009508 |
| PA-40021018 | RCC | 0x40021018 | 0x18 | READ,WRITE | 08001af0, 08007ca4 |
| PA-4002101c | RCC | 0x4002101c | 0x1c | READ,WRITE | 08001ad8, 08007c88 |
| PA-e000e010 | SysTick | 0xe000e010 | 0x0 | READ,WRITE | 080025d0, 08003bc4, 08007ff0, 080094cc, 0800c194, 0800c1c4 |
| PA-e000e014 | SysTick | 0xe000e014 | 0x4 | WRITE | 08003bc4, 0800c194, 0800c1c4 |
| PA-e000e018 | SysTick | 0xe000e018 | 0x8 | WRITE | 080025d0, 08003bc4, 08007ff0, 0800c194, 0800c1c4 |
| PA-e000e100 | NVIC | 0xe000e100 | 0x0 | DATA | 08001750, 080079cc |
| PA-e000e180 | NVIC | 0xe000e180 | 0x80 | DATA,WRITE | 08001410, 08001750, 080079cc |
| PA-e000e400 | NVIC | 0xe000e400 | 0x300 | DATA | 08001750, 080079cc |
| PA-e000ed08 | SCB | 0xe000ed08 | 0x8 | DATA,WRITE | 080017c8, 080025dc, 08007a44, 08009508 |
| PA-e000ed0c | SCB | 0xe000ed0c | 0xc | READ,WRITE | 08001750, 080017b4, 08002f58, 080079cc, 08007a30, 08007a58, 08008cc4 |

## 2. Function index (address -> function -> peripheral base -> callers)

Complete generated table (all 341 functions). `direct callers` are caller
entries (`F-*`); `vec` lists app/boot vector indices whose slot targets the
function. Full call-site detail, indirect/pointer refs and Ghidra's own
`callers` column are in `reference-index-functions.csv`.

| F-id | function | rows | direct callers (entry) | peripheral bases | vec |
|---|---|---|---|---|---|
| F-080000ec | FUN_080000ec | 2 | - | - | - |
| F-080000f4 | thunk_FUN_08003bec | 2 | 080005f0 | - | - |
| F-08000112 | FUN_08000112 | 2 | 08001410 | - | - |
| F-08000120 | boot_vector_1 | 4 | - | - | - |
| F-0800013a | boot_vector_16 | 1 | - | - | - |
| F-08000144 | FUN_08000144 | 69 | 08003328 | - | - |
| F-08000228 | FUN_08000228 | 85 | 08003328 | - | - |
| F-08000306 | FUN_08000306 | 18 | 0800348c | - | - |
| F-08000332 | FUN_08000332 | 41 | 08003328, 0800348c | - | - |
| F-080003ae | FUN_080003ae | 62 | 08000144, 0800044a | - | - |
| F-0800044a | FUN_0800044a | 117 | 08003328 | - | - |
| F-08000598 | FUN_08000598 | 16 | 08003328 | - | - |
| F-080005c8 | FUN_080005c8 | 15 | 08003328 | - | - |
| F-080005f0 | FUN_080005f0 | 15 | 080000ec | - | - |
| F-08000614 | FUN_08000614 | 12 | 08000332, 080003ae, 0800044a, 08000598 | - | - |
| F-08000632 | FUN_08000632 | 13 | 08000332, 080003ae, 08000598 | - | - |
| F-08000652 | FUN_08000652 | 14 | 0800044a | - | - |
| F-08000676 | FUN_08000676 | 33 | - | - | - |
| F-080006e0 | boot_vector_5 | 1 | - | - | - |
| F-080006e2 | FUN_080006e2 | 4 | 0800216c | - | - |
| F-08000848 | FUN_08000848 | 38 | 080027a4 | - | - |
| F-0800089c | FUN_0800089c | 13 | 08002288 | USB_FS@40005c00 | - |
| F-080008c4 | FUN_080008c4 | 13 | 08002288 | USB_FS@40005c00 | - |
| F-0800090c | FUN_0800090c | 5 | 080015a8, 080016f6, 08003bec | - | - |
| F-0800091c | FUN_0800091c | 36 | - | - | - |
| F-0800099c | FUN_0800099c | 9 | - | - | - |
| F-08000b3c | boot_vector_27 | 10 | - | DMA1@40020000, DMA2@40020400 | - |
| F-08000b5c | FUN_08000b5c | 64 | 08000cb4, 0800154c | USB_FS@40005c00, USB_PMA@40006000 | - |
| F-08000c10 | FUN_08000c10 | 60 | 080019d0 | USB_FS@40005c00, USB_PMA@40006000 | - |
| F-08000cb4 | FUN_08000cb4 | 172 | 0800216c | USB_FS@40005c00 | - |
| F-08000e50 | boot_vector_12 | 1 | - | - | - |
| F-08000e52 | FUN_08000e52 | 6 | 0800090c, 08001694, 080016f6, 08001dc0, 08001df8 | - | - |
| F-08000e5e | FUN_08000e5e | 12 | 08001694, 080016f6, 08002090, 08002f58, 08003bec | - | - |
| F-08000e88 | FUN_08000e88 | 18 | - | - | - |
| F-08000eb8 | FUN_08000eb8 | 9 | - | - | - |
| F-08000ed0 | boot_vector_22 | 37 | - | GPIOC@40011000 | - |
| F-08000f3c | boot_vector_56 | 1 | - | - | - |
| F-08000f40 | boot_vector_23 | 55 | - | GPIOA@40010800 | - |
| F-08000fd0 | boot_vector_24 | 37 | - | GPIOC@40011000 | - |
| F-0800103c | boot_vector_26 | 37 | - | GPIOC@40011000 | - |
| F-080010a8 | boot_vector_39 | 19 | - | EXTI@40010400 | - |
| F-080010e4 | FUN_080010e4 | 14 | 08000ed0, 08000fd0, 0800103c, 080010a8 | EXTI@40010400 | - |
| F-08001110 | FUN_08001110 | 3 | 080017dc, 080021d4, 08002f58 | FLASH@40022000 | - |
| F-0800111c | FUN_0800111c | 22 | 080017dc, 080021d4, 08002f58 | FLASH@40022000 | - |
| F-08001158 | FUN_08001158 | 17 | 080011f8 | FLASH@40022000 | - |
| F-08001180 | FUN_08001180 | 5 | 080017dc, 080021d4, 08002f58 | FLASH@40022000 | - |
| F-08001190 | FUN_08001190 | 31 | 080017dc, 080021d4, 08002f58 | FLASH@40022000 | - |
| F-080011e0 | FUN_080011e0 | 6 | 080017dc, 080021d4, 08002f58 | FLASH@40022000 | - |
| F-080011f8 | FUN_080011f8 | 15 | 0800111c, 08001190 | - | - |
| F-0800121c | FUN_0800121c | 66 | 08001474, 08002090, 08002a3c, 08002d4c | - | - |
| F-080012c0 | FUN_080012c0 | 36 | 08002090 | AFIO@40010000 | - |
| F-08001318 | FUN_08001318 | 7 | 08000ed0, 08000f40, 08000fd0, 0800103c, 08001aac | - | - |
| F-08001326 | FUN_08001326 | 2 | 08002090, 08002f58 | - | - |
| F-0800132a | FUN_0800132a | 2 | 08002090, 08002f58 | - | - |
| F-0800132e | FUN_0800132e | 5 | 08001498 | - | - |
| F-08001338 | FUN_08001338 | 9 | 08000c10 | USB_FS@40005c00, USB_PMA@40006000 | - |
| F-08001358 | FUN_08001358 | 8 | 08000b5c | USB_FS@40005c00, USB_PMA@40006000 | - |
| F-08001374 | FUN_08001374 | 6 | 0800282c | USB_FS@40005c00 | - |
| F-0800138c | FUN_0800138c | 30 | 08001ba4 | SYSTEM_UID@1ffff7e8 | - |
| F-08001410 | FUN_08001410 | 37 | 08003bec | NVIC@e000e100 | - |
| F-08001474 | FUN_08001474 | 11 | 08002090 | GPIOC@40011000 | - |
| F-08001498 | FUN_08001498 | 72 | 08001dc0, 08001df8, 08002090 | GPIOC@40011000 | - |
| F-08001548 | boot_vector_3 | 1 | - | - | - |
| F-0800154c | FUN_0800154c | 36 | 08002dc4 | - | - |
| F-080015a8 | FUN_080015a8 | 46 | 08003bec | - | - |
| F-0800165c | FUN_0800165c | 21 | - | - | - |
| F-08001694 | FUN_08001694 | 32 | 08002090 | - | - |
| F-080016f6 | FUN_080016f6 | 18 | 08003bec | - | - |
| F-0800172c | FUN_0800172c | 9 | 08001d9c | - | - |
| F-08001748 | boot_vector_4 | 1 | - | - | - |
| F-0800174a | boot_vector_2 | 1 | - | - | - |
| F-0800174c | FUN_0800174c | 1 | - | - | - |
| F-08001750 | FUN_08001750 | 36 | 08002744, 08002a3c, 08002da4 | NVIC@e000e100, SCB@e000ed00 | - |
| F-080017b4 | FUN_080017b4 | 5 | 08002090, 08003bec | SCB@e000ed00 | - |
| F-080017c8 | FUN_080017c8 | 6 | 08003bec | SCB@e000ed00 | - |
| F-080017dc | FUN_080017dc | 104 | 08003bec | SYSTEM_UID@1ffff7e8 | - |
| F-080018fc | FUN_080018fc | 88 | 0800216c | USB_FS@40005c00, USB_PMA@40006000 | - |
| F-080019d0 | FUN_080019d0 | 51 | 08002dc4 | - | - |
| F-08001a18 | FUN_08001a18 | 10 | 08000c10, 08000e88 | USB_PMA@40006000 | - |
| F-08001a38 | boot_vector_14 | 1 | - | - | - |
| F-08001aac | FUN_08001aac | 17 | 08000f40 | GPIOA@40010800 | - |
| F-08001ad8 | FUN_08001ad8 | 9 | 08002090, 08002158, 08003bec | RCC@40021000 | - |
| F-08001af0 | FUN_08001af0 | 9 | 08002090, 08003bec | RCC@40021000 | - |
| F-08001b08 | FUN_08001b08 | 53 | 08002c78 | RCC@40021000 | - |
| F-08001b98 | FUN_08001b98 | 3 | 08002158 | RCC_BITBAND_ALIAS@42000000 | - |
| F-08001ba4 | FUN_08001ba4 | 95 | 080027a4 | - | - |
| F-08001c7c | FUN_08001c7c | 72 | 08000e88, 08002b2c | - | - |
| F-08001d20 | FUN_08001d20 | 50 | 08002dc4 | USB_FS@40005c00 | - |
| F-08001d9c | FUN_08001d9c | 10 | 08001d20 | USB_FS@40005c00 | - |
| F-08001dbc | boot_vector_11 | 1 | - | - | - |
| F-08001dc0 | FUN_08001dc0 | 17 | 0800090c, 08001694, 080016f6 | - | - |
| F-08001df8 | FUN_08001df8 | 17 | 080016f6 | - | - |
| F-08001e40 | FUN_08001e40 | 22 | 0800154c | USB_FS@40005c00 | - |
| F-08001ea8 | FUN_08001ea8 | 23 | 080019d0, 08002288 | USB_FS@40005c00, USB_PMA@40006000 | - |
| F-08001ee8 | FUN_08001ee8 | 16 | 08000e88 | USB_FS@40005c00 | - |
| F-08001f5c | FUN_08001f5c | 8 | 08000b5c, 08000c10 | USB_FS@40005c00, USB_PMA@40006000 | - |
| F-08001f78 | FUN_08001f78 | 16 | 08002288 | USB_FS@40005c00 | - |
| F-08001fa8 | FUN_08001fa8 | 11 | 0800282c | USB_FS@40005c00 | - |
| F-08001fe8 | FUN_08001fe8 | 67 | 080025dc | FLASH@40022000, RCC@40021000 | - |
| F-08002090 | FUN_08002090 | 64 | 08003bec | GPIOA@40010800, GPIOB@40010c00 | - |
| F-08002158 | FUN_08002158 | 7 | 08002d4c | - | - |
| F-0800216c | FUN_0800216c | 39 | 08002dc4 | USB_FS@40005c00, USB_PMA@40006000 | - |
| F-080021d4 | FUN_080021d4 | 66 | 08002f58, 08003bec | - | - |
| F-08002288 | FUN_08002288 | 87 | 080018fc | USB_FS@40005c00 | - |
| F-08002384 | FUN_08002384 | 15 | - | - | - |
| F-080023c8 | FUN_080023c8 | 15 | - | - | - |
| F-08002484 | FUN_08002484 | 21 | 080018fc | - | - |
| F-080024bc | FUN_080024bc | 12 | 080018fc | - | - |
| F-080024e0 | FUN_080024e0 | 46 | 080018fc | USB_FS@40005c00 | - |
| F-08002568 | FUN_08002568 | 30 | 080018fc | - | - |
| F-080025b0 | FUN_080025b0 | 14 | 08002dc4 | USB_FS@40005c00 | - |
| F-080025d0 | boot_vector_15 | 5 | - | SCS@e000e000, SysTick@e000e010 | - |
| F-080025dc | FUN_080025dc | 26 | - | RCC@40021000, SCB@e000ed00 | - |
| F-0800262c | boot_vector_44 | 23 | - | TIM2@40000000 | - |
| F-08002664 | FUN_08002664 | 3 | 0800262c, 08002744 | - | - |
| F-0800266a | FUN_0800266a | 8 | 08002744 | - | - |
| F-0800267e | FUN_0800267e | 11 | 0800262c | - | - |
| F-08002696 | FUN_08002696 | 8 | 08002744 | - | - |
| F-080026a8 | FUN_080026a8 | 54 | 08002744 | - | - |
| F-08002744 | FUN_08002744 | 32 | 08002090 | TIM2@40000000 | - |
| F-080027a4 | FUN_080027a4 | 50 | 08003bec | - | - |
| F-0800282c | FUN_0800282c | 115 | 08001ba4, 080027a4, 08002f58 | - | - |
| F-080028bc | FUN_080028bc | 113 | 08002f58 | - | - |
| F-080029f8 | FUN_080029f8 | 11 | 0800282c, 08003bec | USART1@40013800 | - |
| F-08002a18 | FUN_08002a18 | 12 | 080028bc, 08002f58 | USART2@40004400 | - |
| F-08002a3c | FUN_08002a3c | 78 | 08002090, 08003bec | GPIOA@40010800, USART1@40013800, USART2@40004400 | - |
| F-08002b2c | boot_vector_53 | 14 | - | USART1@40013800 | - |
| F-08002b58 | boot_vector_54 | 58 | - | USART2@40004400 | - |
| F-08002be8 | FUN_08002be8 | 8 | 08002a3c | - | - |
| F-08002bfc | FUN_08002bfc | 7 | 080029f8, 08002a18 | - | - |
| F-08002c0a | FUN_08002c0a | 25 | 08002b2c, 08002b58 | - | - |
| F-08002c48 | FUN_08002c48 | 22 | 08002a3c | - | - |
| F-08002c78 | FUN_08002c78 | 66 | 08002a3c | - | - |
| F-08002d24 | FUN_08002d24 | 3 | 08002b2c, 08002b58 | - | - |
| F-08002d2c | FUN_08002d2c | 3 | 080029f8, 08002a18 | - | - |
| F-08002d4c | FUN_08002d4c | 14 | 08002090 | GPIOA@40010800 | - |
| F-08002d7c | FUN_08002d7c | 10 | 08002d4c | - | - |
| F-08002da4 | FUN_08002da4 | 10 | 08002d4c | - | - |
| F-08002dc4 | FUN_08002dc4 | 184 | - | USB_FS@40005c00 | - |
| F-08002e80 | thunk_FUN_08002dc4 | 1 | - | - | - |
| F-08002f28 | boot_vector_6 | 1 | - | - | - |
| F-08002f2c | FUN_08002f2c | 14 | 08000b5c, 0800282c | USB_PMA@40006000 | - |
| F-08002f58 | FUN_08002f58 | 325 | 080027a4 | GPIOB@40010c00, SCB@e000ed00 | - |
| F-080032e0 | FUN_080032e0 | 14 | 0800138c | - | - |
| F-08003328 | FUN_08003328 | 131 | 0800348c | - | - |
| F-0800348c | FUN_0800348c | 693 | 080032e0 | - | - |
| F-08003b68 | FUN_08003b68 | 16 | 0800348c | - | - |
| F-08003b8c | FUN_08003b8c | 21 | 0800348c | - | - |
| F-08003bba | FUN_08003bba | 5 | 080032e0 | - | - |
| F-08003bc4 | FUN_08003bc4 | 17 | 08001aac | SysTick@e000e010 | - |
| F-08003bec | FUN_08003bec | 112 | - | - | - |
| F-080050ec | FUN_080050ec | 2 | - | - | - |
| F-080050f4 | thunk_FUN_0800c1ec | 2 | 0800569c | - | - |
| F-08005100 | app_vector_1 | 4 | - | - | - |
| F-0800511a | app_vector_16 | 1 | - | - | - |
| F-08005124 | FUN_08005124 | 15 | 080058c4, 080073f8, 08007f20 | - | - |
| F-08005148 | FUN_08005148 | 6 | 08005156, 0800515a | - | - |
| F-08005156 | FUN_08005156 | 2 | 08007f20, 080087fc | - | - |
| F-0800515a | FUN_0800515a | 8 | - | - | - |
| F-0800516c | FUN_0800516c | 9 | 080087fc | - | - |
| F-08005184 | FUN_08005184 | 6 | 08007f20, 080087fc | - | - |
| F-08005192 | FUN_08005192 | 13 | 08007f20 | - | - |
| F-080051ac | FUN_080051ac | 117 | 0800b8f8 | - | - |
| F-080052fa | FUN_080052fa | 69 | 0800b8f8 | - | - |
| F-080053de | FUN_080053de | 85 | 0800b8f8 | - | - |
| F-080054bc | FUN_080054bc | 18 | 0800ba5c | - | - |
| F-080054e8 | FUN_080054e8 | 41 | 0800b8f8, 0800ba5c | - | - |
| F-0800554a | FUN_0800554a | 12 | 080051ac, 080054e8, 080055a6, 08005642 | - | - |
| F-08005568 | FUN_08005568 | 14 | 080051ac | - | - |
| F-080055a6 | FUN_080055a6 | 62 | 080051ac, 080052fa | - | - |
| F-08005642 | FUN_08005642 | 16 | 0800b8f8 | - | - |
| F-08005674 | FUN_08005674 | 15 | 0800b8f8 | - | - |
| F-0800569c | FUN_0800569c | 62 | 080050ec | - | - |
| F-080056c0 | FUN_080056c0 | 13 | 080054e8, 080055a6, 08005642 | - | - |
| F-080056e0 | FUN_080056e0 | 33 | - | - | - |
| F-080058c4 | FUN_080058c4 | 74 | - | - | - |
| F-0800596c | app_vector_5 | 1 | - | - | - |
| F-0800596e | FUN_0800596e | 4 | 08009008 | - | - |
| F-08005b2c | FUN_08005b2c | 38 | 080097a4 | - | - |
| F-08005b80 | FUN_08005b80 | 13 | 08009134 | USB_FS@40005c00 | - |
| F-08005ba8 | FUN_08005ba8 | 13 | 08009134 | USB_FS@40005c00 | - |
| F-08005bf0 | FUN_08005bf0 | 1 | 08006f8c, 0800c1ec | - | - |
| F-08005e1c | app_vector_27 | 10 | - | DMA1@40020000, DMA2@40020400 | - |
| F-08005e3c | FUN_08005e3c | 65 | 08005f94, 08006b60 | USB_FS@40005c00, USB_PMA@40006000 | - |
| F-08005ef4 | FUN_08005ef4 | 64 | 08007b54 | USB_FS@40005c00, USB_PMA@40006000 | - |
| F-08005f94 | FUN_08005f94 | 178 | 08009008 | USB_FS@40005c00 | - |
| F-0800614c | app_vector_12 | 1 | - | - | - |
| F-0800614e | FUN_0800614e | 12 | , 0800569c, 08006bc4, 080073f8, 08007f20, 0800802c, 080087fc, 080089e0, 08008cc4, 0800982c, 0800a0c0, 0800a1a0, 0800aaa4 | - | - |
| F-0800617e | FUN_0800617e | 6 | 0800720c | - | - |
| F-08006198 | FUN_08006198 | 18 | - | - | - |
| F-080061c8 | FUN_080061c8 | 9 | - | - | - |
| F-080061e0 | app_vector_22 | 37 | - | GPIOC@40011000 | - |
| F-0800624c | app_vector_56 | 22 | - | - | - |
| F-0800628c | app_vector_23 | 58 | - | GPIOA@40010800 | - |
| F-08006320 | app_vector_24 | 37 | - | GPIOC@40011000 | - |
| F-0800638c | app_vector_26 | 37 | - | GPIOC@40011000 | - |
| F-080063f8 | app_vector_39 | 16 | - | - | - |
| F-08006428 | FUN_08006428 | 3 | 080061e0, 0800624c, 0800628c, 08006320, 0800638c, 080063f8 | EXTI@40010400 | - |
| F-08006434 | FUN_08006434 | 14 | 080061e0, 0800624c, 08006320, 0800638c, 080063f8 | EXTI@40010400 | - |
| F-08006460 | FUN_08006460 | 1 | 08008cc4 | - | - |
| F-08006464 | FUN_08006464 | 3 | 0800907c, 0800a1a0 | FLASH@40022000 | - |
| F-08006470 | FUN_08006470 | 22 | 0800907c, 0800a1a0 | FLASH@40022000 | - |
| F-080064ac | FUN_080064ac | 17 | 0800656c | FLASH@40022000 | - |
| F-080064d4 | FUN_080064d4 | 7 | 08008cc4 | FLASH@40022000 | - |
| F-080064e8 | FUN_080064e8 | 5 | 0800907c, 0800a1a0 | FLASH@40022000 | - |
| F-080064f8 | FUN_080064f8 | 36 | 0800907c, 0800a1a0 | FLASH@40022000 | - |
| F-08006554 | FUN_08006554 | 6 | 0800907c, 0800a1a0 | FLASH@40022000 | - |
| F-0800656c | FUN_0800656c | 14 | 08006470, 080064f8 | - | - |
| F-0800658c | FUN_0800658c | 66 | 08006780, 0800683c, 08008cc4, 08009ab8, 08009e88 | - | - |
| F-08006634 | FUN_08006634 | 37 | 08008cc4 | AFIO@40010000 | - |
| F-08006690 | FUN_08006690 | 3 | 0800720c, 0800c1ec | - | - |
| F-08006696 | FUN_08006696 | 7 | 080061e0, 0800628c, 08006320, 0800638c, 08006bc4, 08007c58, 08009558, 0800c1ec | - | - |
| F-080066a4 | FUN_080066a4 | 2 | 08008cc4, 0800982c, 0800a0c0 | - | - |
| F-080066a8 | FUN_080066a8 | 2 | 08008cc4, 0800982c, 0800a0c0 | - | - |
| F-080066ac | FUN_080066ac | 9 | 08005ef4 | USB_FS@40005c00, USB_PMA@40006000 | - |
| F-080066cc | FUN_080066cc | 8 | 08005e3c | USB_FS@40005c00, USB_PMA@40006000 | - |
| F-080066e8 | FUN_080066e8 | 6 | 0800982c | USB_FS@40005c00 | - |
| F-08006700 | FUN_08006700 | 24 | 0800c1ec | SYSTEM_UID@1ffff7e8 | - |
| F-08006744 | FUN_08006744 | 20 | - | SYSTEM_UID@1ffff7e8 | - |
| F-0800677c | FUN_0800677c | 1 | 08009558 | - | - |
| F-0800677e | app_vector_3 | 1 | - | - | - |
| F-08006780 | FUN_08006780 | 15 | 08008cc4 | GPIOA@40010800, GPIOB@40010c00 | - |
| F-080067b4 | FUN_080067b4 | 15 | 080069a0 | GPIOB@40010c00 | - |
| F-080067e0 | FUN_080067e0 | 34 | 08006b48 | - | - |
| F-0800683c | FUN_0800683c | 19 | 08008cc4 | GPIOB@40010c00 | - |
| F-08006878 | FUN_08006878 | 15 | 080069a0 | GPIOB@40010c00 | - |
| F-080069a0 | FUN_080069a0 | 41 | 08006a10 | - | - |
| F-08006a10 | FUN_08006a10 | 9 | 08006bc4, 080073f8, 0800802c | - | - |
| F-08006a28 | FUN_08006a28 | 27 | 080069a0 | GPIOB@40010c00 | - |
| F-08006a68 | FUN_08006a68 | 25 | 080067e0, 080069a0 | GPIOB@40010c00 | - |
| F-08006aa4 | FUN_08006aa4 | 23 | 080067e0, 080069a0 | GPIOB@40010c00 | - |
| F-08006adc | FUN_08006adc | 15 | 080067e0, 080069a0 | GPIOB@40010c00 | - |
| F-08006b08 | FUN_08006b08 | 25 | 080067e0, 080069a0 | GPIOB@40010c00 | - |
| F-08006b48 | FUN_08006b48 | 105 | 08006bc4, 08007090, 08007370, 080073f8, 0800802c, 0800a1a0, 0800aaa4 | - | - |
| F-08006b54 | FUN_08006b54 | 6 | 080067b4, 08006878, 08006a28, 08006a68, 08006aa4, 08006adc, 08006b08 | - | - |
| F-08006b60 | FUN_08006b60 | 37 | 08009f00 | - | - |
| F-08006bc0 | thunk_FUN_080089e0 | 1 | 08008cc4 | - | - |
| F-08006bc4 | FUN_08006bc4 | 354 | 08008cc4 | GPIOA@40010800 | - |
| F-08006f8c | FUN_08006f8c | 53 | 08008cc4, 0800c1ec | - | - |
| F-08007054 | FUN_08007054 | 22 | 08006744 | - | - |
| F-08007090 | FUN_08007090 | 156 | 0800c1ec | - | - |
| F-0800720c | FUN_0800720c | 23 | 08007090 | GPIOB@40010c00 | - |
| F-08007250 | FUN_08007250 | 104 | 0800c1ec | - | - |
| F-0800734c | FUN_0800734c | 1 | 08006f8c | - | - |
| F-08007350 | FUN_08007350 | 11 | 08007efc | - | - |
| F-08007370 | FUN_08007370 | 48 | 0800aaa4, 0800c1ec | - | - |
| F-080073f4 | app_vector_4 | 1 | - | - | - |
| F-080073f8 | FUN_080073f8 | 526 | 08006bc4, 08007370, 0800c1ec | - | - |
| F-080079c8 | app_vector_2 | 1 | - | - | - |
| F-080079ca | FUN_080079ca | 1 | - | - | - |
| F-080079cc | FUN_080079cc | 37 | 08009744, 08009ab8, 08009ee0 | NVIC@e000e100, SCB@e000ed00 | - |
| F-08007a30 | FUN_08007a30 | 5 | 08008cc4 | SCB@e000ed00 | - |
| F-08007a44 | FUN_08007a44 | 6 | 0800c1ec | SCB@e000ed00 | - |
| F-08007a58 | FUN_08007a58 | 8 | 0800a1a0 | SCB@e000ed00 | - |
| F-08007a74 | FUN_08007a74 | 94 | 08009008 | USB_FS@40005c00, USB_PMA@40006000 | - |
| F-08007b54 | FUN_08007b54 | 53 | 08009f00 | - | - |
| F-08007ba0 | FUN_08007ba0 | 12 | 08005ef4, 08006198 | USB_PMA@40006000 | - |
| F-08007bc4 | app_vector_14 | 1 | - | - | - |
| F-08007c34 | FUN_08007c34 | 15 | 08007370, 0800802c, 0800a1a0 | - | - |
| F-08007c58 | FUN_08007c58 | 19 | 0800628c | GPIOA@40010800 | - |
| F-08007c88 | FUN_08007c88 | 11 | 08008cc4, 08008ff4 | RCC@40021000 | - |
| F-08007ca4 | FUN_08007ca4 | 11 | 08008cc4 | RCC@40021000 | - |
| F-08007cc0 | FUN_08007cc0 | 67 | 08009da0 | RCC@40021000 | - |
| F-08007d6c | FUN_08007d6c | 3 | 08008ff4 | RCC_BITBAND_ALIAS@42000000 | - |
| F-08007d78 | FUN_08007d78 | 112 | 08006198, 08009c04, 08009cd8 | - | - |
| F-08007e78 | FUN_08007e78 | 54 | 08009f00 | USB_FS@40005c00 | - |
| F-08007efc | FUN_08007efc | 10 | 08007e78 | USB_FS@40005c00 | - |
| F-08007f1c | app_vector_11 | 1 | - | - | - |
| F-08007f20 | FUN_08007f20 | 64 | 080087fc | - | - |
| F-08007fec | thunk_FUN_08008c14 | 1 | 08009508 | - | - |
| F-08007ff0 | app_vector_15 | 5 | - | SCS@e000e000, SysTick@e000e010 | - |
| F-08007ffc | thunk_FUN_08009f00 | 1 | - | - | - |
| F-0800802c | FUN_0800802c | 757 | 080097a4 | - | - |
| F-080087fc | FUN_080087fc | 142 | 0800802c, 0800a1a0 | - | - |
| F-080089e0 | FUN_080089e0 | 45 | 08007370 | - | - |
| F-08008a60 | FUN_08008a60 | 22 | 08006b60 | USB_FS@40005c00 | - |
| F-08008ac8 | FUN_08008ac8 | 26 | 08007b54, 08009134 | USB_FS@40005c00, USB_PMA@40006000 | - |
| F-08008b0c | FUN_08008b0c | 16 | 08006198 | USB_FS@40005c00 | - |
| F-08008b84 | FUN_08008b84 | 8 | 08005e3c, 08005ef4 | USB_FS@40005c00, USB_PMA@40006000 | - |
| F-08008ba0 | FUN_08008ba0 | 16 | 08009134 | USB_FS@40005c00 | - |
| F-08008bd0 | FUN_08008bd0 | 12 | 0800982c | USB_FS@40005c00 | - |
| F-08008c14 | FUN_08008c14 | 70 | - | FLASH@40022000, RCC@40021000 | - |
| F-08008cc4 | FUN_08008cc4 | 257 | 0800c1ec | GPIOA@40010800, GPIOB@40010c00, GPIOC@40011000, SCB@e000ed00 | - |
| F-08008ff4 | FUN_08008ff4 | 7 | 08009e88 | - | - |
| F-08009008 | FUN_08009008 | 44 | 08009f00 | USB_FS@40005c00, USB_PMA@40006000 | - |
| F-0800907c | FUN_0800907c | 70 | 08008cc4, 0800a1a0 | - | - |
| F-08009134 | FUN_08009134 | 92 | 08007a74 | USB_FS@40005c00 | - |
| F-08009244 | FUN_08009244 | 16 | - | - | - |
| F-0800928c | FUN_0800928c | 16 | - | - | - |
| F-080092b4 | FUN_080092b4 | 72 | - | USB_FS@40005c00, USB_FS_BASE_LITERAL@40005000 | - |
| F-08009370 | FUN_08009370 | 21 | 08007a74 | - | - |
| F-080093a8 | FUN_080093a8 | 12 | 08007a74 | - | - |
| F-080093cc | FUN_080093cc | 50 | 08007a74 | USB_FS@40005c00 | - |
| F-08009460 | FUN_08009460 | 32 | 08007a74 | - | - |
| F-080094ac | FUN_080094ac | 14 | 08009f00 | USB_FS@40005c00 | - |
| F-080094cc | FUN_080094cc | 17 | 08008cc4 | SysTick@e000e010 | - |
| F-08009508 | FUN_08009508 | 26 | - | RCC@40021000, SCB@e000ed00 | - |
| F-08009558 | app_vector_44 | 94 | - | GPIOB@40010c00, TIM2@40000000 | - |
| F-0800965c | FUN_0800965c | 3 | 08009558, 08009744 | - | - |
| F-08009662 | FUN_08009662 | 10 | 08009744 | - | - |
| F-0800967a | FUN_0800967a | 12 | 08009558 | - | - |
| F-08009692 | FUN_08009692 | 10 | 08009744 | - | - |
| F-080096a8 | FUN_080096a8 | 54 | 08009744 | - | - |
| F-08009744 | FUN_08009744 | 32 | 08008cc4 | TIM2@40000000 | - |
| F-080097a4 | FUN_080097a4 | 50 | 0800c1ec | - | - |
| F-0800982c | FUN_0800982c | 167 | 0800802c, 080097a4, 0800a1a0 | GPIOA@40010800 | - |
| F-080098ec | FUN_080098ec | 102 | 0800802c, 080089e0, 08008cc4, 0800a0c0, 0800a1a0, 0800aaa4, 0800c1ec | - | - |
| F-08009a04 | FUN_08009a04 | 11 | 0800982c | USART1@40013800 | - |
| F-08009a24 | FUN_08009a24 | 24 | 08007f20 | USART1@40013800 | - |
| F-08009a4c | FUN_08009a4c | 12 | 080098ec | USART2@40004400 | - |
| F-08009a70 | FUN_08009a70 | 11 | 08008cc4, 0800aaa4 | USART1@40013800 | - |
| F-08009a90 | FUN_08009a90 | 13 | 0800569c, 080058c4 | USART3@40004800 | - |
| F-08009ab8 | FUN_08009ab8 | 107 | 08008cc4 | GPIOA@40010800, GPIOB@40010c00, USART1@40013800, USART2@40004400, USART3@40004800 | - |
| F-08009c04 | app_vector_53 | 14 | - | USART1@40013800 | - |
| F-08009c30 | app_vector_54 | 69 | - | USART2@40004400 | - |
| F-08009cd8 | app_vector_55 | 14 | - | USART3@40004800 | - |
| F-08009d04 | FUN_08009d04 | 10 | 08009ab8 | - | - |
| F-08009d1c | FUN_08009d1c | 7 | 08009a04, 08009a24, 08009a4c, 08009a70, 08009a90 | - | - |
| F-08009d2a | FUN_08009d2a | 28 | 08009c04, 08009c30, 08009cd8 | - | - |
| F-08009d6a | FUN_08009d6a | 24 | 08009ab8 | - | - |
| F-08009da0 | FUN_08009da0 | 71 | 08009ab8 | - | - |
| F-08009e5c | FUN_08009e5c | 3 | 08009c04, 08009c30, 08009cd8 | - | - |
| F-08009e64 | FUN_08009e64 | 3 | 08009a04, 08009a24, 08009a4c, 08009a70, 08009a90 | - | - |
| F-08009e88 | FUN_08009e88 | 14 | 08008cc4 | GPIOA@40010800 | - |
| F-08009eb8 | FUN_08009eb8 | 11 | 08009e88 | - | - |
| F-08009ee0 | FUN_08009ee0 | 10 | 08009e88 | - | - |
| F-08009f00 | FUN_08009f00 | 224 | - | USB_FS@40005c00 | - |
| F-0800a0c0 | FUN_0800a0c0 | 56 | 08007090, 08008cc4, 0800a1a0, 0800aaa4, 0800c1ec | GPIOB@40010c00 | - |
| F-0800a170 | app_vector_6 | 1 | - | - | - |
| F-0800a174 | FUN_0800a174 | 16 | 08005e3c, 0800982c | USB_PMA@40006000 | - |
| F-0800a1a0 | FUN_0800a1a0 | 841 | 080097a4 | - | - |
| F-0800aaa4 | FUN_0800aaa4 | 1179 | 0800c1ec | - | - |
| F-0800b8b0 | FUN_0800b8b0 | 14 | 08006700, 080087fc | - | - |
| F-0800b8f8 | FUN_0800b8f8 | 131 | 0800ba5c | - | - |
| F-0800ba5c | FUN_0800ba5c | 693 | 0800b8b0 | - | - |
| F-0800c138 | FUN_0800c138 | 16 | 0800ba5c | - | - |
| F-0800c15c | FUN_0800c15c | 21 | 0800ba5c | - | - |
| F-0800c18a | FUN_0800c18a | 5 | 0800b8b0 | - | - |
| F-0800c194 | FUN_0800c194 | 19 | 080067e0, 08006b48 | SysTick@e000e010 | - |
| F-0800c1c4 | FUN_0800c1c4 | 17 | 08007c58 | SysTick@e000e010 | - |
| F-0800c1ec | FUN_0800c1ec | 220 | - | GPIOB@40010c00, GPIOC@40011000 | - |

### 2.1 Targeted anchor index (peripheral -> functions -> callers)

Machine-selected anchors relevant to the BT auto-switch investigation
(all rows also exist in the full table/CSV):

| PA-id | peripheral | address | kinds | F-id | function | direct callers (entry) | app vec |
|---|---|---|---|---|---|---|---|
| PA-40000000 | TIM2 | 0x40000000 | PARAM | F-0800262c | boot_vector_44 | - | - |
| PA-40000000 | TIM2 | 0x40000000 | PARAM | F-08002744 | FUN_08002744 | 08002090 | - |
| PA-40000000 | TIM2 | 0x40000000 | PARAM | F-08009558 | app_vector_44 | - | - |
| PA-40000000 | TIM2 | 0x40000000 | PARAM | F-08009744 | FUN_08009744 | 08008cc4 | - |
| PA-40004400 | USART2 | 0x40004400 | PARAM | F-08002a18 | FUN_08002a18 | 080028bc, 08002f58 | - |
| PA-40004400 | USART2 | 0x40004400 | PARAM | F-08002a3c | FUN_08002a3c | 08002090, 08003bec | - |
| PA-40004400 | USART2 | 0x40004400 | PARAM | F-08002b58 | boot_vector_54 | - | - |
| PA-40004400 | USART2 | 0x40004400 | PARAM | F-08009a4c | FUN_08009a4c | 080098ec | - |
| PA-40004400 | USART2 | 0x40004400 | PARAM | F-08009ab8 | FUN_08009ab8 | 08008cc4 | - |
| PA-40004400 | USART2 | 0x40004400 | PARAM | F-08009c30 | app_vector_54 | - | - |
| PA-40004800 | USART3 | 0x40004800 | PARAM | F-08009a90 | FUN_08009a90 | 0800569c, 080058c4 | - |
| PA-40004800 | USART3 | 0x40004800 | PARAM | F-08009ab8 | FUN_08009ab8 | 08008cc4 | - |
| PA-40004800 | USART3 | 0x40004800 | PARAM | F-08009cd8 | app_vector_55 | - | - |
| PA-40010400 | EXTI | 0x40010400 | READ | F-080010e4 | FUN_080010e4 | 08000ed0, 08000fd0, 0800103c, 080010a8 | - |
| PA-40010400 | EXTI | 0x40010400 | READ | F-08006434 | FUN_08006434 | 080061e0, 0800624c, 08006320, 0800638c, 080063f8 | - |
| PA-40010414 | EXTI | 0x40010414 | READ,WRITE | F-080010a8 | boot_vector_39 | - | - |
| PA-40010414 | EXTI | 0x40010414 | READ,WRITE | F-080010e4 | FUN_080010e4 | 08000ed0, 08000fd0, 0800103c, 080010a8 | - |
| PA-40010414 | EXTI | 0x40010414 | READ,WRITE | F-08006428 | FUN_08006428 | 080061e0, 0800624c, 0800628c, 08006320, 0800638c, 080063f8 | - |
| PA-40010414 | EXTI | 0x40010414 | READ,WRITE | F-08006434 | FUN_08006434 | 080061e0, 0800624c, 08006320, 0800638c, 080063f8 | - |
| PA-40013800 | USART1 | 0x40013800 | PARAM | F-080029f8 | FUN_080029f8 | 0800282c, 08003bec | - |
| PA-40013800 | USART1 | 0x40013800 | PARAM | F-08002a3c | FUN_08002a3c | 08002090, 08003bec | - |
| PA-40013800 | USART1 | 0x40013800 | PARAM | F-08002b2c | boot_vector_53 | - | - |
| PA-40013800 | USART1 | 0x40013800 | PARAM | F-08009a04 | FUN_08009a04 | 0800982c | - |
| PA-40013800 | USART1 | 0x40013800 | PARAM | F-08009a24 | FUN_08009a24 | 08007f20 | - |
| PA-40013800 | USART1 | 0x40013800 | PARAM | F-08009a70 | FUN_08009a70 | 08008cc4, 0800aaa4 | - |
| PA-40013800 | USART1 | 0x40013800 | PARAM | F-08009ab8 | FUN_08009ab8 | 08008cc4 | - |
| PA-40013800 | USART1 | 0x40013800 | PARAM | F-08009c04 | app_vector_53 | - | - |
| PA-e000e010 | SysTick | 0xe000e010 | READ,WRITE | F-080025d0 | boot_vector_15 | - | - |
| PA-e000e010 | SysTick | 0xe000e010 | READ,WRITE | F-08003bc4 | FUN_08003bc4 | 08001aac | - |
| PA-e000e010 | SysTick | 0xe000e010 | READ,WRITE | F-08007ff0 | app_vector_15 | - | - |
| PA-e000e010 | SysTick | 0xe000e010 | READ,WRITE | F-080094cc | FUN_080094cc | 08008cc4 | - |
| PA-e000e010 | SysTick | 0xe000e010 | READ,WRITE | F-0800c194 | FUN_0800c194 | 080067e0, 08006b48 | - |
| PA-e000e010 | SysTick | 0xe000e010 | READ,WRITE | F-0800c1c4 | FUN_0800c1c4 | 08007c58 | - |
| PA-e000e014 | SysTick | 0xe000e014 | WRITE | F-08003bc4 | FUN_08003bc4 | 08001aac | - |
| PA-e000e014 | SysTick | 0xe000e014 | WRITE | F-0800c194 | FUN_0800c194 | 080067e0, 08006b48 | - |
| PA-e000e014 | SysTick | 0xe000e014 | WRITE | F-0800c1c4 | FUN_0800c1c4 | 08007c58 | - |
| PA-e000e018 | SysTick | 0xe000e018 | WRITE | F-080025d0 | boot_vector_15 | - | - |
| PA-e000e018 | SysTick | 0xe000e018 | WRITE | F-08003bc4 | FUN_08003bc4 | 08001aac | - |
| PA-e000e018 | SysTick | 0xe000e018 | WRITE | F-08007ff0 | app_vector_15 | - | - |
| PA-e000e018 | SysTick | 0xe000e018 | WRITE | F-0800c194 | FUN_0800c194 | 080067e0, 08006b48 | - |
| PA-e000e018 | SysTick | 0xe000e018 | WRITE | F-0800c1c4 | FUN_0800c1c4 | 08007c58 | - |

## 3. Vector tables: boot copy at 0x0 (0x08000000) vs live VTOR app table at 0x5000 (0x08005000)

Both tables hold **59 entries** (indices 0..58 = 16 core exceptions + 43
IRQs); code begins at `0x080000EC` (boot) and `0x080050EC` (app).
File offsets equal `0x0000 + 4*index` (boot, the copy at the flash base
`0x08000000`) and `0x5000 + 4*index` (app table at `0x08005000`).

### 3.1 Which table is live, and when (VTOR path)

| step | site | instruction / effect | evidence |
|---|---|---|---|
| reset | `0x08000000` | boot table active (initial SP `0x20001088`, reset `0x08000121`) | flash offset 0x0; P-02 |
| boot SystemInit | `0x08002618` in `FUN_080025dc` | `str r0,[r1]` -> `0xE000ED08` = `0x08000000` | V-VTOR-1 |
| boot -> app handoff | `0x08001410` | reads app SP `*(0x08005000)=0x20001E10`, reset `*(0x08005004)=0x08005101`; `bx r0` at `0x08001464` -> `0x08005100` | V-VTOR-2 (`08001444`, `08001450`, `08001458`, `08001464`) |
| app SystemInit | `0x08009508` | writes `0x08000000` to VTOR at `0x08009544` | listing 08009544 |
| app_main | `0x0800c1ec` | `r1=0x5000` (`0800c1ec`), `r0=0x08000000` (`0800c1f0`), `bl 0x08007a44` (`0800c1f4`); `0x08007a44` computes `(0x5000 & 0x1FFFFF80) | 0x08000000 = 0x08005000` and stores to `0xE000ED08` at `0x08007a4c` | V-VTOR-1, literals `08007a50=0x1FFFFF80`, `08007a54=0xE000ED08` |

**Consequence:** before `0x0800c1f4` the CPU uses the boot copy at
`0x08000000`; from `0x0800c1f4` onward interrupts use the app table at
`0x08005000`. In particular vector 55 is `0x0800013b` (default_handler) in
the boot copy but `0x08009cd9` (`app_vector_55`, USART3) in the live table.

### 3.2 Full vector table (boot vs app)

| V-id | idx | exception / IRQ | boot raw @0x0 | boot entry name | app raw @0x5000 | app entry name | cmp |
|---|---|---|---|---|---|---|---|
| V-00 | 0 | MSP (initial stack pointer) | 0x20001088 | (initial MSP) | 0x20001e10 | (initial MSP) | DIFF |
| V-01 | 1 | Reset | 0x08000121 | boot_vector_1 | 0x08005101 | app_vector_1 | DIFF |
| V-02 | 2 | NMI | 0x0800174b | boot_vector_2 | 0x080079c9 | app_vector_2 | DIFF |
| V-03 | 3 | HardFault | 0x08001549 | boot_vector_3 | 0x0800677f | app_vector_3 | DIFF |
| V-04 | 4 | MemManage | 0x08001749 | boot_vector_4 | 0x080073f5 | app_vector_4 | DIFF |
| V-05 | 5 | BusFault | 0x080006e1 | boot_vector_5 | 0x0800596d | app_vector_5 | DIFF |
| V-06 | 6 | UsageFault | 0x08002f29 | boot_vector_6 | 0x0800a171 | app_vector_6 | DIFF |
| V-07 | 7 | Reserved (vector 7) | 0x00000000 | out_of_image_00000000 | 0x00000000 | out_of_image_00000000 | same |
| V-08 | 8 | Reserved (vector 8) | 0x00000000 | out_of_image_00000000 | 0x00000000 | out_of_image_00000000 | same |
| V-09 | 9 | Reserved (vector 9) | 0x00000000 | out_of_image_00000000 | 0x00000000 | out_of_image_00000000 | same |
| V-10 | 10 | Reserved (vector 10) | 0x00000000 | out_of_image_00000000 | 0x00000000 | out_of_image_00000000 | same |
| V-11 | 11 | SVCall | 0x08001dbd | boot_vector_11 | 0x08007f1d | app_vector_11 | DIFF |
| V-12 | 12 | DebugMon | 0x08000e51 | boot_vector_12 | 0x0800614d | app_vector_12 | DIFF |
| V-13 | 13 | Reserved (vector 13) | 0x00000000 | out_of_image_00000000 | 0x00000000 | out_of_image_00000000 | same |
| V-14 | 14 | PendSV | 0x08001a39 | boot_vector_14 | 0x08007bc5 | app_vector_14 | DIFF |
| V-15 | 15 | SysTick | 0x080025d1 | boot_vector_15 | 0x08007ff1 | app_vector_15 | DIFF |
| V-16 | 16 | IRQ0 WWDG | 0x0800013b | default_handler | 0x0800511b | app_vector_16 | DIFF |
| V-17 | 17 | IRQ1 PVD | 0x0800013b | default_handler | 0x0800511b | app_vector_16 | DIFF |
| V-18 | 18 | IRQ2 TAMPER | 0x0800013b | default_handler | 0x0800511b | app_vector_16 | DIFF |
| V-19 | 19 | IRQ3 RTC | 0x0800013b | default_handler | 0x0800511b | app_vector_16 | DIFF |
| V-20 | 20 | IRQ4 FLASH | 0x0800013b | default_handler | 0x0800511b | app_vector_16 | DIFF |
| V-21 | 21 | IRQ5 RCC | 0x0800013b | default_handler | 0x0800511b | app_vector_16 | DIFF |
| V-22 | 22 | IRQ6 EXTI0 | 0x08000ed1 | boot_vector_22 | 0x080061e1 | app_vector_22 | DIFF |
| V-23 | 23 | IRQ7 EXTI1 | 0x08000f41 | boot_vector_23 | 0x0800628d | app_vector_23 | DIFF |
| V-24 | 24 | IRQ8 EXTI2 | 0x08000fd1 | boot_vector_24 | 0x08006321 | app_vector_24 | DIFF |
| V-25 | 25 | IRQ9 EXTI3 | 0x0800013b | default_handler | 0x0800511b | app_vector_16 | DIFF |
| V-26 | 26 | IRQ10 EXTI4 | 0x0800103d | boot_vector_26 | 0x0800638d | app_vector_26 | DIFF |
| V-27 | 27 | IRQ11 DMA1_Channel1 | 0x08000b3d | boot_vector_27 | 0x08005e1d | app_vector_27 | DIFF |
| V-28 | 28 | IRQ12 DMA1_Channel2 | 0x0800013b | default_handler | 0x0800511b | app_vector_16 | DIFF |
| V-29 | 29 | IRQ13 DMA1_Channel3 | 0x080c013b | out_of_image_080c013b | 0x0800511b | app_vector_16 | DIFF |
| V-30 | 30 | IRQ14 DMA1_Channel4 | 0x0800013b | default_handler | 0x0800511b | app_vector_16 | DIFF |
| V-31 | 31 | IRQ15 DMA1_Channel5 | 0x0800013b | default_handler | 0x0800511b | app_vector_16 | DIFF |
| V-32 | 32 | IRQ16 DMA1_Channel6 | 0x0800013b | default_handler | 0x0800511b | app_vector_16 | DIFF |
| V-33 | 33 | IRQ17 DMA1_Channel7 | 0x0800013b | default_handler | 0x0800511b | app_vector_16 | DIFF |
| V-34 | 34 | IRQ18 ADC1_2 | 0x0800013b | default_handler | 0x0800511b | app_vector_16 | DIFF |
| V-35 | 35 | IRQ19 USB_HP_CAN1_TX | 0x0800013b | default_handler | 0x0800511b | app_vector_16 | DIFF |
| V-36 | 36 | IRQ20 USB_LP_CAN1_RX0 | 0x08002e81 | thunk_FUN_08002dc4 | 0x08007ffd | thunk_FUN_08009f00 | DIFF |
| V-37 | 37 | IRQ21 CAN1_RX1 | 0x0800013b | default_handler | 0x0800511b | app_vector_16 | DIFF |
| V-38 | 38 | IRQ22 CAN1_SCE | 0x0800013b | default_handler | 0x0800511b | app_vector_16 | DIFF |
| V-39 | 39 | IRQ23 EXTI9_5 | 0x080010a9 | boot_vector_39 | 0x080063f9 | app_vector_39 | DIFF |
| V-40 | 40 | IRQ24 TIM1_BRK | 0x0800013b | default_handler | 0x0800511b | app_vector_16 | DIFF |
| V-41 | 41 | IRQ25 TIM1_UP | 0x0800013b | default_handler | 0x0800511b | app_vector_16 | DIFF |
| V-42 | 42 | IRQ26 TIM1_TRG_COM | 0x0800013b | default_handler | 0x0800511b | app_vector_16 | DIFF |
| V-43 | 43 | IRQ27 TIM1_CC | 0x0800013b | default_handler | 0x0800511b | app_vector_16 | DIFF |
| V-44 | 44 | IRQ28 TIM2 | 0x0800262d | boot_vector_44 | 0x08009559 | app_vector_44 | DIFF |
| V-45 | 45 | IRQ29 TIM3 | 0x0800013b | default_handler | 0x0800511b | app_vector_16 | DIFF |
| V-46 | 46 | IRQ30 TIM4 | 0x0800013b | default_handler | 0x0800511b | app_vector_16 | DIFF |
| V-47 | 47 | IRQ31 I2C1_EV | 0x0800013b | default_handler | 0x0800511b | app_vector_16 | DIFF |
| V-48 | 48 | IRQ32 I2C1_ER | 0x0800013b | default_handler | 0x0800511b | app_vector_16 | DIFF |
| V-49 | 49 | IRQ33 I2C2_EV | 0x0800013b | default_handler | 0x0800511b | app_vector_16 | DIFF |
| V-50 | 50 | IRQ34 I2C2_ER | 0x0800013b | default_handler | 0x0800511b | app_vector_16 | DIFF |
| V-51 | 51 | IRQ35 SPI1 | 0x0800013b | default_handler | 0x0800511b | app_vector_16 | DIFF |
| V-52 | 52 | IRQ36 SPI2 | 0x0800013b | default_handler | 0x0800511b | app_vector_16 | DIFF |
| V-53 | 53 | IRQ37 USART1 | 0x08002b2d | boot_vector_53 | 0x08009c05 | app_vector_53 | DIFF |
| V-54 | 54 | IRQ38 USART2 | 0x08002b59 | boot_vector_54 | 0x08009c31 | app_vector_54 | DIFF |
| V-55 | 55 | IRQ39 USART3 | 0x0800013b | default_handler | 0x08009cd9 | app_vector_55 | DIFF |
| V-56 | 56 | IRQ40 EXTI15_10 | 0x08000f3d | boot_vector_56 | 0x0800624d | app_vector_56 | DIFF |
| V-57 | 57 | IRQ41 RTC_Alarm | 0x0800013b | default_handler | 0x0800511b | app_vector_16 | DIFF |
| V-58 | 58 | IRQ42 USBWakeUp | 0x0800013b | default_handler | 0x0800511b | app_vector_16 | DIFF |

Notes on the vector table:

- `0x0800013a` is `b 0x0800013a` (infinite loop) — the default handler.
  Ghidra calls it `boot_vector_16` because vector 16 was the first slot
  referencing it; every boot slot with raw `0x0800013b` points there.
- Boot slot 29 raw `0x080c013b` has no function entry in this 64 KB image
  (`out_of_image_080c013b`); classify it as an INVALID/reserved slot and do
  not treat it as a handler.
- SysTick handler is app vector 15 `0x08007ff1` (`app_vector_15`), boot
  vector 15 `0x080025d1`.

## 4. FUN_08007d78 — complete channel-ID / caller map

Signature from `decompiled/08007d78.c`: `void FUN_08007d78(int param_1, uint param_2)`
where `param_1` is the received byte and `param_2` is the channel ID. Entry
`F-08007d78` (`0x08007d78`, 112 listing rows, body 240 bytes).

### 4.1 Channel ownership gate (VERIFIED_STATIC)

| listing | instruction | effect |
|---|---|---|
| `08007d7e` | `cmp r5,#0x1` | r5 = state `+0x8` (`0x20000166`) |
| `08007d80` | `bne 0x08007d88` | if `+0x8 != 1` proceed and (re)bind channel |
| `08007d82` | `ldrb r3,[r2,#0x12]` | read current owner channel `0x20000170` |
| `08007d84` | `cmp r3,r1` | compare owner vs incoming channel |
| `08007d86` | `bne 0x08007dc6` | different channel returns immediately (no state change) |
| `08007d88` | `strb r1,[r2,#0x12]` | store incoming channel as owner |

State object: `DAT_08007e68 = 0x2000015e` (literal `@0x08007e68`);
buffer literals: `08007e6c=0x200007d2`, `08007e70=0x200003f2`, `08007e74=0x20000227`.

| field | address | access | sites | example |
|---|---|---|---|---|
| `+0x4` | `0x20000162` | WRITE | 08007e56 | `strb r6,[r2,#0x4]` |
| `+0x5` | `0x20000163` | READ,WRITE | 08007d8a, 08007df8, 08007e12, 08007e48 | `ldrb r4,[r2,#0x5]` |
| `+0x6` | `0x20000164` | READ,WRITE | 08007d8c, 08007db8, 08007dfa, 08007e10 | `ldrb r7,[r2,#0x6]` |
| `+0x7` | `0x20000165` | READ,WRITE | 08007da6, 08007dd4, 08007de2, 08007de8, 08007e04, 08007e1a | `ldrb r4,[r4,#0x7]` |
| `+0x8` | `0x20000166` | READ,WRITE | 08007d7c, 08007e5c | `ldrb r5,[r2,#0x8]` |
| `+0x9` | `0x20000167` | WRITE | 08007dc2, 08007e62 | `strb r6,[r2,#0x9]` |
| `+0x10` | `0x2000016e` | READ,WRITE | 08007daa, 08007db2, 08007dba, 08007e08, 08007e18 | `ldrb r1,[r2,#0x10]` |
| `+0x11` | `0x2000016f` | WRITE | 08007dc0 | `strb r6,[r2,#0x11]` |
| `+0x12` | `0x20000170` | READ,WRITE | 08007d82, 08007d88 | `ldrb r3,[r2,#0x12]` |
| `+0x1c` | `0x2000017a` | READ,WRITE | 08007da4, 08007dcc, 08007de0, 08007dea, 08007e02, 08007e16 | `ldrh r1,[r1,#0x1c]` |
| `+0x1e` | `0x2000017c` | READ,WRITE | 08007e06, 08007e1e, 08007e28, 08007e4a | `ldrh r4,[r2,#0x1e]` |
| `+0x20` | `0x2000017e` | WRITE | 08007e5e | `strh r3,[r2,#0x20]` |
| `+0x22` | `0x20000180` | WRITE | 08007dc4, 08007e64 | `strh r3,[r2,#0x22]` |

Completion branch (frame accepted, channel compare at `08007e58`):

| channel | branch | state writes |
|---|---|---|
| `param_2 == 2` (USART1) | `08007e5a beq 0x08007e62` | `08007e62 strb r6,[r2,#0x9]` -> `0x20000167=1`; `08007e64 strh r3,[r2,#0x22]` -> `0x20000180=0` |
| `param_2 != 2` (channels 0 and 6) | fallthrough `08007e5c`/`08007e5e` | `0x20000166 (+0x8)=1`; `0x2000017e (+0x20)=0` |

### 4.2 Complete caller / channel map (all 3 call sites in the image)

| ref | channel | callsite | caller | param source | decompiled call | trigger |
|---|---|---|---|---|---|---|
| `CH-0` | **0** | `080061b6` `bl 0x08007d78` | `08006198` `FUN_08006198` | `080061b2` `movs r1,#0x0` | `decompiled/08006198.c:13` `FUN_08007d78(*(undefined *)(iVar1 + uVar2),0);` | indirect (no static caller edge; presumed USB HID OUT callback) |
| `CH-2` | **2** | `08009c24` `b.w 0x08007d78` | `08009c04` `app_vector_53` | `08009c22` `movs r1,#0x2` | `decompiled/08009c04.c:13` `FUN_08007d78(uVar2,2);` | app vector[53] USART1 (IRQ 37) |
| `CH-6` | **6** | `08009cf8` `b.w 0x08007d78` | `08009cd8` `app_vector_55` | `08009cf6` `movs r1,#0x6` | `decompiled/08009cd8.c:13` `FUN_08007d78(uVar2,6);` | app vector[55] USART3 (IRQ 39) |

- **CH-0 (channel 0)** — caller `08006198` `FUN_08006198`: indirect (no static caller edge; presumed USB HID OUT callback). Evidence: listing xrefs to 08006198: 0 rows; literal pointers to 08006198 (thumb/non-thumb) in flash_64k.bin: 0 hits; buffer for the call is DAT_080061c4=0x200002f9. Completion: param_2 != 2 branch -> 0x20000166 (+0x8)=1, 0x2000017e (+0x20)=0 (0x08007e5c-0x08007e60).
- **CH-2 (channel 2)** — caller `08009c04` `app_vector_53`: app vector[53] USART1 (IRQ 37). Evidence: app table 0x080050d4 = 0x08009c05 (entry 0x08009c04); boot table 0x080000d4 = 0x08002b2d (boot_vector_53). Completion: param_2 == 2 branch -> 0x20000167 (+0x9)=1, 0x20000180 (+0x22)=0 (0x08007e62-0x08007e64).
- **CH-6 (channel 6)** — caller `08009cd8` `app_vector_55`: app vector[55] USART3 (IRQ 39). Evidence: app table 0x080050dc = 0x08009cd9 (entry 0x08009cd8); boot table 0x080000dc = 0x0800013b (default_handler). Completion: param_2 != 2 branch -> 0x20000166 (+0x8)=1, 0x2000017e (+0x20)=0 (0x08007e5c-0x08007e60).
- **USART2 is NOT a caller** (CH-USART2): `app_vector_54` (`0x08009c30`) has
  no reference to `08007d78`. It owns a separate DSP-frame parser:
  `08009cae cmp r2,#0x7f` (3x7F sync at `08009c50-08009cbe`), 17-byte
  payload at `0x200007ea`, then G0[2] bit1 update at `08009c8c`/`08009c96`.
  Therefore the complete channel set is `{0, 2, 6}` — there is no channel 4
  (or any other) caller in this image.

**Closure:** the listing has exactly 3 rows, outside `FUN_08007d78`'s own
body, whose `references` cell contains `08007d78:` (at `080061b6`,
`08009c24`, `08009cf8`); none is a computed call, pointer table or PARAM
reference. Every other row in the image with text `08007d78` is a body row
of the function itself.

## 5. USART3 RX contradiction — settled

**Verdict (VERIFIED_STATIC): USART3 has a complete firmware RX path.**
The received byte is read through `app_vector_55` (`0x08009cd8`) and
forwarded to `FUN_08007d78(byte, 6)` (channel 6). The earlier 'USART3 has
no RX path / TX-only' baseline error is explained by reading the **boot**
vector table copy at `0x08000000`, whose slot 55 is `0x0800013b` (the
`default_handler` self-loop). The **live** table after `app_main` sets VTOR
is at `0x08005000`, whose slot 55 is `0x08009cd9` -> `app_vector_55`.

| ref | kind | source | locator | observed | note |
|---|---|---|---|---|---|
| U3-01 | vector | verified-run/input/flash_64k.bin | app table 0x080050dc (index 55) | 0x08009cd9 -> entry 0x08009cd8 app_vector_55 (USART3 IRQ39) | boot table 0x080000dc = 0x0800013b (default_handler; Ghidra name boot_vector_16); reading the boot table is the source of the 'no USART3 RX' contradiction |
| U3-02 | decompiled | verified-run/evidence/decompiled/08009cd8.c | lines 2 and 13 | void app_vector_55(void); FUN_08007d78(uVar2,6); | ghidra_functions.csv: 08009cd8 app_vector_55, body 38 bytes |
| U3-03 | listing | verified-run/evidence/listing.tsv | 08009cd8-08009cfc | base literal 0x08009d00=0x40004800; 08009ce2 bl 0x08009d2a(SR,0x525); 08009cec bl 0x08009e5c(DR); 08009cf6 movs r1,#0x6; 08009cf8 b.w 0x08007d78 | full RX ISR body, tail-call forwards received byte to channel 6 |
| U3-04 | listing | verified-run/evidence/listing.tsv | 08009b5e-08009b9e | USART3 base 0x40004800 configured (08009da0), RXNEIE set (08009d6a,0x525,1), UE set (08009d04,1) | same init sequence as USART1 (0x40013800) and USART2 (0x40004400) |
| U3-05 | listing | verified-run/evidence/listing.tsv | 08009bd2-08009be6 + 08007a12 | r0=0x27 (IRQ39) struct {0x27,1,1,1}; bl 080079cc -> str.w r6,[r0,#0x100] @0xE000E100 (NVIC ISER) | NVIC IRQ39 is enabled alongside RXNEIE; a TX-only path would need neither |
| U3-06 | listing | verified-run/evidence/listing.tsv | 08008ce4-08008cf0 + 08007c92 | RCC_APB1ENR (0x4002101C) bit18 USART3EN set via 08007c88 | USART2EN is the preceding 1<<17 enable at 08008ce6/08008ce8 |
| U3-07 | listing | verified-run/evidence/listing.tsv | 08009ac6-08009af0 | GPIOB (0x40010C00) pin mask 0x800 (PB11) configured with 0x48 pull-up selector | PB11 = USART3_RX per startup-clock-dsp.md; PB10=USART3_TX configured with AF mode at 08009b1c-08009b24 |
| U3-08 | verdict | derived from U3-01..U3-07 | USART3 RX contradiction | USART3 DOES have a static RX path: app_vector_55 -> FUN_08007d78(byte, 6); the 'no RX' claim is false | the contradiction came from reading boot vector table 0x08000000 index 55 (0x0800013b default handler) instead of live VTOR table 0x08005000 index 55 (0x08009cd9) |
| U3-09 | unknown | static analysis boundary | PB11 board net / ATS2825 TX | external wiring of PB11 and whether ATS2825 drives it is UNKNOWN (no schematic/capture in repo) | static firmware evidence proves the MCU-side RX channel exists; hardware capture required to prove the peer source |

**What is settled:** the MCU-side USART3 RX ISR, USART3 pin config,
USART3 peripheral config + RXNEIE + UE, NVIC IRQ39 enable, and the
`app_vector_55 -> FUN_08007d78(byte, 6)` forwarding path all exist and
are mutually consistent. The earlier 'USART3 RX' caveat must be treated as
resolved; both catalogues cite channel 6 / `0x08009cd8` as a live peer
input path.

**What remains UNKNOWN (hardware-pending, not a static claim):** whether
PB11 is actually wired to an ATS2825 TX line, and what byte values the
peer sends. Static evidence proves the MCU path exists, not that the
source is connected.

## 6. Baseline corrections and closures

| ref | kind | subject | finding | note |
|---|---|---|---|---|
| `C-01` | correction | verified-run/input/flash_64k.bin + decompiled | vector[26]=0x0800638d -> app_vector_26 = EXTI4 (IRQ10), mask 0x10; vector[39]=0x080063f9 -> app_vector_39 = EXTI9_5 (IRQ23), mask 0x20 (line 5 only) | brief listed 0x0800638d as EXTI9_5; the EXTI9_5 handler is 0x080063f8 |
| `C-02` | correction | verified-run/input/flash_64k.bin | 0x0800624d -> app_vector_56 = EXTI15_10 (IRQ40), masks 0x2000/0x4000/0x8000 (lines 13/14/15) | not to be confused with EXTI9_5 |
| `C-03` | correction | verified-run/input/flash_64k.bin | USART slots: boot 53/54/55 = 0x08002b2d/0x08002b59/0x0800013b; app 53/54/55 = 0x08009c05/0x08009c31/0x08009cd9 | never infer USART handlers from the boot table at 0x0 |
| `C-04` | closure | verified-run/evidence/listing.tsv | only EXTI_PR 0x40010414 is written; 0x40010400 (IMR) read-only; no writes to IMR/RTSR/FTSR/SWIER | consequence is UNKNOWN: with reset-default IMR=0 these IRQ handlers cannot fire without a writer outside the flash image; do not assume EXTI events drive auto-switch |
| `C-05` | negative | verified-run/evidence/listing.tsv | exactly 3 call sites: 080061b6 (ch 0), 08009c24 (ch 2), 08009cf8 (ch 6) | USART2 app_vector_54 is NOT a FUN_08007d78 caller |

- Vector table reading rule: always state which table (boot @0x0 or app
  @0x5000) a handler address came from. The live table changes at
  `0800c1f4` (VTOR write).
- EXTI9_5 is vector 39 / `0x080063f8`, not `0x0800638c` (`0x0800638c` is
  vector 26 / EXTI4). EXTI15_10 is vector 56 / `0x0800624c`.
- EXTI handlers exist at vectors 22/23/24/26/39/56, but the listing has no
  write to EXTI IMR/RTSR/FTSR/SWIER (C-04). Under reset defaults (IMR=0)
  they cannot fire unless something outside this flash image configures
  EXTI. Treat EXTI-driven auto-switch as UNKNOWN, not established.
- `0x0800628c` (vector 23 / EXTI1, `app_vector_23`) does not call
  `FUN_08006434`; its decompiled body polls `FUN_08006696(..., 2)` (GPIO IDR
  bit test) in a loop and calls `FUN_08007c58` — see `decompiled/0800628c.c`.

## 7. Call-edge summary

Call-site index: `reference-index-call-edges.csv` (1288 edges). Edge kinds:
`UNCONDITIONAL_CALL` (direct `bl`/tail `b.w`), `COMPUTED_CALL`/`COMPUTED_JUMP`
(`blx rN`/`bx rN` with a resolved target in `references`), `UNCONDITIONAL_JUMP`
(branch to another function entry), `PARAM`/`DATA`/`READ` (function pointer
passed or read from data). `READ` pointer refs are not call edges; they are
how Ghidra's `callers` column sometimes records pointer tables (scatter
handlers, callbacks).

Edge kind counts: `COMPUTED_CALL`=8, `COMPUTED_JUMP`=3, `UNCONDITIONAL_CALL`=1273, `UNCONDITIONAL_JUMP`=4.

## 8. Verification

Every invocation re-derives all sections and checks 29 assertions (pins,
vector words, listing instructions/references, resolved literals and
decompiled lines). Re-run:

```
python3 python-zac009/tools/build_reference_index.py --check
python3 -m unittest discover -s python-zac009/tests -p 'test_reference_index.py'
```
