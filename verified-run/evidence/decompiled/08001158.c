
undefined4 FUN_08001158(void)

{
  undefined4 uVar1;
  
  uVar1 = 4;
  if ((*(uint *)(DAT_0800117c + 0xc) & 1) != 0) {
    return 1;
  }
  if (*(int *)(DAT_0800117c + 0xc) << 0x1d < 0) {
    uVar1 = 2;
  }
  else if (*(int *)(DAT_0800117c + 0xc) << 0x1b < 0) {
    return 3;
  }
  return uVar1;
}

