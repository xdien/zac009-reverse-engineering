
void FUN_08005b80(int param_1)

{
  int iVar1;
  
  iVar1 = DAT_08005ba4 + param_1 * 4;
  if (*(int *)(iVar1 + 0xc00) << 0x11 < 0) {
    *(uint *)(iVar1 + 0xc00) = *(uint *)(iVar1 + 0xc00) & 0x8f8f | 0xc080;
  }
  return;
}

