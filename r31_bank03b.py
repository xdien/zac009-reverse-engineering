from pathlib import Path
fw = Path('input/flash_64k.bin').read_bytes()
for name, va in [('b03_0',0x0800D23E), ('b03_1',0x0800D11E)]:
    b = fw[va-0x08000000:va-0x08000000+288]
    print(name)
    for r in range(28,36):
        print(f' r{r}:', b[r*8:r*8+8].hex(' '))
