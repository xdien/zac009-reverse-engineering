
void FUN_08008b0c(int param_1,int param_2)

{
  uint uVar1;
  int iVar2;
  
  iVar2 = param_1 * 4 + DAT_08008b38;
  uVar1 = *(uint *)(iVar2 + 0xc00) & 0xbf8f;
  if (param_2 << 0x13 < 0) {
    uVar1 = uVar1 ^ 0x1000;
  }
  if (param_2 << 0x12 < 0) {
    uVar1 = uVar1 ^ 0x2000;
  }
  *(uint *)(iVar2 + 0xc00) = uVar1 | 0x8080;
  return;
}

