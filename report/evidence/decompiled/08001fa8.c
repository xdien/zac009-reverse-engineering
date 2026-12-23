
void FUN_08001fa8(int param_1)

{
  int iVar1;
  
  iVar1 = param_1 * 4 + DAT_08001fc8;
  *(uint *)(iVar1 + 0xc00) = *(uint *)(iVar1 + 0xc00) & 0x8fbf ^ 0x30 | 0x8080;
  return;
}

