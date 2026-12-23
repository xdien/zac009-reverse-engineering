
void FUN_0800089c(int param_1)

{
  int iVar1;
  
  iVar1 = DAT_080008c0 + param_1 * 4;
  if (*(int *)(iVar1 + 0xc00) << 0x11 < 0) {
    *(uint *)(iVar1 + 0xc00) = *(uint *)(iVar1 + 0xc00) & 0x8f8f | 0xc080;
  }
  return;
}

