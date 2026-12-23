
void FUN_0800111c(undefined4 param_1)

{
  int iVar1;
  int iVar2;
  
  iVar2 = FUN_080011f8(0xb0000);
  iVar1 = DAT_08001154;
  if (iVar2 == 4) {
    *(uint *)(DAT_08001154 + 0x10) = *(uint *)(DAT_08001154 + 0x10) | 2;
    *(undefined4 *)(iVar1 + 0x14) = param_1;
    *(uint *)(iVar1 + 0x10) = *(uint *)(iVar1 + 0x10) | 0x40;
    FUN_080011f8(0xb0000);
    *(uint *)(iVar1 + 0x10) = *(uint *)(iVar1 + 0x10) & 0x1ffd;
  }
  return;
}

