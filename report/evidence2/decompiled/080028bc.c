
void FUN_080028bc(uint param_1,uint param_2,uint param_3)

{
  byte bVar1;
  int iVar2;
  uint uVar3;
  uint uVar4;
  int iVar5;
  uint uVar6;
  
  iVar5 = DAT_080029e0;
  uVar6 = 0;
  if (param_1 < 0x40) {
    uVar4 = 8;
  }
  else {
    uVar4 = 0x30;
  }
  bVar1 = *(char *)(DAT_080029e0 + 6) + 1;
  *(byte *)(DAT_080029e0 + 6) = bVar1;
  if (200 < bVar1) {
    *(undefined *)(iVar5 + 6) = 0;
  }
  if (8 < uVar4) {
    param_3 = (uint)*(byte *)(iVar5 + 6);
  }
  *DAT_080029e4 = 0;
  FUN_08002a18(0x5a);
  FUN_08002a18(0x5a);
  FUN_08002a18(0x5a);
  FUN_08002a18(0xee);
  FUN_08002a18(0x51);
  FUN_08002a18(1);
  FUN_08002a18(3);
  FUN_08002a18(param_1);
  FUN_08002a18(param_2);
  FUN_08002a18(param_3);
  FUN_08002a18(*(undefined *)(iVar5 + 5));
  FUN_08002a18(uVar4);
  iVar2 = DAT_080029e8;
  uVar4 = param_1 ^ 0x53 ^ param_2 ^ param_3 ^ (uint)*(byte *)(iVar5 + 5) ^ uVar4;
  if (param_1 < 0x40) {
    uVar3 = 0;
    iVar5 = DAT_080029ec + param_2 * 0x70;
    do {
      if (param_1 == 4) {
        iVar2 = DAT_080029f0 + param_2 * 0x78;
LAB_080029a4:
        iVar2 = iVar2 + param_3 * 8;
LAB_080029a8:
        uVar6 = (uint)*(byte *)(iVar2 + uVar3);
      }
      else {
        if (param_1 == 1) {
LAB_08002994:
          iVar2 = iVar5 + param_3 * 8;
          goto LAB_080029a8;
        }
        if (param_1 == 2) {
          iVar2 = DAT_080029f4 + param_2 * 0x60;
          goto LAB_080029a4;
        }
        if (param_1 == 3) goto LAB_08002994;
      }
      uVar4 = uVar4 ^ uVar6;
      FUN_08002a18(uVar6);
      uVar3 = uVar3 + 1 & 0xff;
    } while (uVar3 < 8);
  }
  else {
    uVar6 = 0;
    do {
      uVar4 = uVar4 ^ *(byte *)(iVar2 + uVar6);
      FUN_08002a18((uint)*(byte *)(iVar2 + uVar6));
      uVar6 = uVar6 + 1 & 0xff;
    } while (uVar6 < 0x30);
  }
  FUN_08002a18(param_2);
  FUN_08002a18(param_3);
  FUN_08002a18(uVar4 ^ param_2 ^ param_3);
  FUN_08002a18(0xaa);
  return;
}

