
void FUN_080008c4(int param_1)

{
  int iVar1;
  
  iVar1 = DAT_080008e8 + param_1 * 4;
  if (*(int *)(iVar1 + 0xc00) << 0x19 < 0) {
    *(uint *)(iVar1 + 0xc00) = *(uint *)(iVar1 + 0xc00) & 0x8f8f | 0x80c0;
  }
  return;
}

