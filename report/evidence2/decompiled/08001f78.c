
void FUN_08001f78(int param_1,int param_2)

{
  uint uVar1;
  int iVar2;
  
  iVar2 = param_1 * 4 + DAT_08001fa4;
  uVar1 = *(uint *)(iVar2 + 0xc00) & 0x8fbf;
  if (param_2 << 0x1b < 0) {
    uVar1 = uVar1 ^ 0x10;
  }
  if (param_2 << 0x1a < 0) {
    uVar1 = uVar1 ^ 0x20;
  }
  *(uint *)(iVar2 + 0xc00) = uVar1 | 0x8080;
  return;
}

