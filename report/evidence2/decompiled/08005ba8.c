
void FUN_08005ba8(int param_1)

{
  int iVar1;
  
  iVar1 = DAT_08005bcc + param_1 * 4;
  if (*(int *)(iVar1 + 0xc00) << 0x19 < 0) {
    *(uint *)(iVar1 + 0xc00) = *(uint *)(iVar1 + 0xc00) & 0x8f8f | 0x80c0;
  }
  return;
}

