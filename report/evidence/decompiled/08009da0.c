
void FUN_08009da0(int param_1,int *param_2)

{
  ushort uVar1;
  uint uVar2;
  undefined auStack_20 [8];
  int local_18;
  int local_14;
  
  *(ushort *)(param_1 + 0x10) = *(ushort *)((int)param_2 + 6) | *(ushort *)(param_1 + 0x10) & 0xcfff
  ;
  *(ushort *)(param_1 + 0xc) =
       *(ushort *)(param_2 + 1) | *(ushort *)(param_2 + 2) |
       *(ushort *)((int)param_2 + 10) | *(ushort *)(param_1 + 0xc) & 0xe9f3;
  *(ushort *)(param_1 + 0x14) = *(ushort *)(param_2 + 3) | *(ushort *)(param_1 + 0x14) & 0xfcff;
  FUN_08007cc0(auStack_20);
  if (param_1 == DAT_08009e58) {
    local_18 = local_14;
  }
  if ((int)((uint)*(ushort *)(param_1 + 0xc) << 0x10) < 0) {
    uVar2 = (uint)(local_18 * 0x19) / (uint)(*param_2 << 1);
  }
  else {
    uVar2 = (uint)(local_18 * 0x19) / (uint)(*param_2 << 2);
  }
  if ((int)((uint)*(ushort *)(param_1 + 0xc) << 0x10) < 0) {
    uVar1 = (ushort)(((uVar2 % 100) * 8 + 0x32) / 100) & 7;
  }
  else {
    uVar1 = (ushort)(((uVar2 % 100) * 0x10 + 0x32) / 100) & 0xf;
  }
  *(ushort *)(param_1 + 8) = uVar1 | (ushort)(uVar2 / 100 << 4);
  return;
}

