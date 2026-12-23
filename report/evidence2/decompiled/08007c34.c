
undefined4 FUN_08007c34(int param_1)

{
  uint uVar1;
  
  uVar1 = 0;
  do {
    if (*(byte *)(DAT_08007c54 + param_1 * 0x10 + uVar1) - 0x21 < 0x5e) {
      return 1;
    }
    uVar1 = uVar1 + 1 & 0xff;
  } while (uVar1 < 0xf);
  return 0;
}

