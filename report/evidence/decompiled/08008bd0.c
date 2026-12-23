
void FUN_08008bd0(int param_1)

{
  int iVar1;
  
  iVar1 = DAT_08008bf4 + param_1 * 4;
  *(uint *)(iVar1 + 0xc00) = *(uint *)(iVar1 + 0xc00) & 0x8fbf ^ 0x30 | 0x8080;
  return;
}

