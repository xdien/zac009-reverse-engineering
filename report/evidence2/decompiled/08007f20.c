
undefined4 FUN_08007f20(char *param_1,undefined4 param_2,undefined2 param_3,int param_4)

{
  int iVar1;
  int iVar2;
  byte bVar3;
  int iVar4;
  uint uVar5;
  uint uVar6;
  
  bVar3 = FUN_08005184(param_2);
  uVar6 = (uint)bVar3;
  FUN_08005156(DAT_08007fd4,0x50);
  for (; iVar2 = DAT_08007fd8, *param_1 != '\0'; param_1 = param_1 + 1) {
    FUN_08009a24();
  }
  *(undefined2 *)(DAT_08007fd8 + 0x26) = param_3;
  *(undefined2 *)(iVar2 + 0x24) = 0;
  *(undefined *)(iVar2 + 0xd) = 1;
  uVar5 = 0;
  *(undefined *)(iVar2 + 0xe) = 0;
  iVar1 = DAT_08007fd4;
  while( true ) {
    if (*(ushort *)(iVar2 + 0x26) < *(ushort *)(iVar2 + 0x24)) {
      FUN_0800614e(200);
      *(undefined *)(iVar2 + 0xd) = 0;
      return 0;
    }
    iVar4 = FUN_08005192(iVar1 + uVar5,param_2,uVar6);
    if (iVar4 == 0) break;
    uVar5 = uVar5 + 1 & 0xff;
    if (0x4f < uVar5) {
      uVar5 = 0;
    }
  }
  FUN_0800614e(200);
  *(undefined *)(iVar2 + 0xd) = 0;
  if (param_4 == 0) {
    FUN_0800614e(1);
    FUN_08005156(param_2,0x50);
    FUN_0800614e(1);
    FUN_08005124(param_2,uVar6 + uVar5 + iVar1,0x50 - uVar6);
  }
  return 1;
}

