
undefined4 FUN_080064ac(void)

{
  undefined4 uVar1;
  
  uVar1 = 4;
  if ((*(uint *)(DAT_080064d0 + 0xc) & 1) != 0) {
    return 1;
  }
  if (*(int *)(DAT_080064d0 + 0xc) << 0x1d < 0) {
    uVar1 = 2;
  }
  else if (*(int *)(DAT_080064d0 + 0xc) << 0x1b < 0) {
    return 3;
  }
  return uVar1;
}

