
void FUN_08007a74(void)

{
  byte bVar1;
  int *piVar2;
  undefined uVar3;
  int iVar4;
  byte bVar5;
  byte *pbVar6;
  
  piVar2 = DAT_08007b40;
  iVar4 = 2;
  pbVar6 = (byte *)*DAT_08007b40;
  bVar1 = pbVar6[1];
  if ((*pbVar6 & 0x7f) == 0) {
    if (bVar1 == 9) {
      iVar4 = FUN_08009370();
    }
    else if (bVar1 == 5) {
      if ((((0x7f < pbVar6[3]) || (pbVar6[2] != 0)) || (*(short *)(pbVar6 + 4) != 0)) ||
         (pbVar6[10] != 0)) {
        uVar3 = 8;
        goto LAB_08007b3a;
      }
      iVar4 = 0;
    }
    else if (bVar1 == 3) {
      if ((pbVar6[3] == 1) && (*(short *)(pbVar6 + 4) == 0)) {
        iVar4 = FUN_080093a8();
      }
    }
    else if (((bVar1 == 1) && (pbVar6[3] == 1)) &&
            ((*(short *)(pbVar6 + 4) == 0 && ((int)((uint)pbVar6[9] << 0x1a) < 0)))) {
      iVar4 = FUN_08009134();
    }
  }
  else {
    bVar5 = *pbVar6 & 0x7f;
    if (bVar5 == 1) {
      if (bVar1 == 0xb) {
        iVar4 = FUN_08009460();
      }
    }
    else if (bVar5 == 2) {
      if (bVar1 == 1) {
        iVar4 = FUN_08009134();
      }
      else if (bVar1 == 3) {
        iVar4 = FUN_080093cc();
      }
    }
  }
  if ((iVar4 == 0) || (iVar4 = (**(code **)(*DAT_08007b44 + 0x14))(bVar1), iVar4 != 3)) {
    if (iVar4 == 0) {
      uVar3 = 6;
      *(undefined4 *)(DAT_08007b4c + ((*DAT_08007b48 & 0xffff) + 2) * 2) = 0;
      *DAT_08007b50 = 0x30;
    }
    else {
      uVar3 = 8;
    }
  }
  else {
    uVar3 = 9;
  }
LAB_08007b3a:
  *(undefined *)(*piVar2 + 8) = uVar3;
  return;
}

