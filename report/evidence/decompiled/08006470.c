
void FUN_08006470(undefined4 param_1)

{
  int iVar1;
  int iVar2;
  
  iVar2 = FUN_0800656c(0xb0000);
  iVar1 = DAT_080064a8;
  if (iVar2 == 4) {
    *(uint *)(DAT_080064a8 + 0x10) = *(uint *)(DAT_080064a8 + 0x10) | 2;
    *(undefined4 *)(iVar1 + 0x14) = param_1;
    *(uint *)(iVar1 + 0x10) = *(uint *)(iVar1 + 0x10) | 0x40;
    FUN_0800656c(0xb0000);
    *(uint *)(iVar1 + 0x10) = *(uint *)(iVar1 + 0x10) & 0x1ffd;
  }
  return;
}

