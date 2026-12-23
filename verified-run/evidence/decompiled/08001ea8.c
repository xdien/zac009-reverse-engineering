
void FUN_08001ea8(int param_1,uint param_2)

{
  uint uVar1;
  
  if (param_2 < 0x3f) {
    uVar1 = param_2 >> 1;
    if ((param_2 & 1) != 0) {
      uVar1 = uVar1 + 1;
    }
    uVar1 = uVar1 << 10;
  }
  else {
    uVar1 = param_2 >> 5;
    if ((param_2 & 0x1f) == 0) {
      uVar1 = uVar1 - 1 & 0xffff;
    }
    uVar1 = uVar1 << 10 | 0x8000;
  }
  *(uint *)(DAT_08001ee4 + ((*DAT_08001ee0 & 0xffff) + param_1 * 8) * 2) = uVar1;
  return;
}

