
void FUN_08008ac8(int param_1,uint param_2)

{
  uint uVar1;
  uint *puVar2;
  
  puVar2 = (uint *)(DAT_08008b08 + ((*DAT_08008b04 & 0xffff) + param_1 * 8 + 6) * 2);
  if (0x3e < param_2) {
    uVar1 = param_2 >> 5;
    if ((param_2 & 0x1f) == 0) {
      uVar1 = uVar1 - 1 & 0xffff;
    }
    *puVar2 = uVar1 << 10 | 0x8000;
    return;
  }
  uVar1 = param_2 >> 1;
  if ((param_2 & 1) != 0) {
    uVar1 = uVar1 + 1 & 0xffff;
  }
  *puVar2 = uVar1 << 10;
  return;
}

