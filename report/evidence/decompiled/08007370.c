
void FUN_08007370(uint param_1)

{
  byte *pbVar1;
  int iVar2;
  int iVar3;
  uint uVar4;
  
  if (6 < param_1) {
    param_1 = 0;
  }
  iVar2 = FUN_08007c34(param_1);
  if (iVar2 == 0) {
    FUN_080073f8(3,param_1);
  }
  else {
    *DAT_080073e4 = 0xffff;
    FUN_080073f8(1,param_1);
  }
  FUN_080089e0();
  *DAT_080073e8 = 0xffff;
  FUN_080073f8(0);
  iVar2 = DAT_080073ec;
  uVar4 = 0;
  iVar3 = DAT_080073ec + param_1 * 0x10;
  do {
    *(undefined *)(iVar2 + uVar4) = *(undefined *)(iVar3 + uVar4);
    uVar4 = uVar4 + 1 & 0xff;
  } while (uVar4 < 0xf);
  FUN_08006b48(0x80,DAT_080073ec,0xf);
  pbVar1 = DAT_080073f0;
  if (param_1 != *DAT_080073f0) {
    *DAT_080073f0 = (byte)param_1;
    FUN_08006b48(0x10,pbVar1,1);
    return;
  }
  return;
}

