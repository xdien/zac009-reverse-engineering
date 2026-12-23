
void FUN_080064f8(undefined2 *param_1,undefined4 param_2)

{
  int iVar1;
  int iVar2;
  
  iVar2 = FUN_0800656c(0x2000);
  iVar1 = DAT_08006550;
  if (iVar2 == 4) {
    *(uint *)(DAT_08006550 + 0x10) = *(uint *)(DAT_08006550 + 0x10) | 1;
    *param_1 = (short)param_2;
    iVar2 = FUN_0800656c(0x2000);
    if (iVar2 == 4) {
      param_1[1] = (short)((uint)param_2 >> 0x10);
      FUN_0800656c(0x2000);
      *(uint *)(iVar1 + 0x10) = *(uint *)(iVar1 + 0x10) & 0x1ffe;
    }
    else {
      *(uint *)(iVar1 + 0x10) = *(uint *)(iVar1 + 0x10) & 0x1ffe;
    }
  }
  return;
}

