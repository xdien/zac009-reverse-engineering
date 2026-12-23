
void FUN_080018fc(void)

{
  byte bVar1;
  int *piVar2;
  byte bVar3;
  undefined uVar4;
  byte *pbVar5;
  int iVar6;
  uint uVar7;
  
  piVar2 = DAT_080019bc;
  pbVar5 = (byte *)*DAT_080019bc;
  bVar1 = pbVar5[1];
  if ((*pbVar5 & 0x7f) == 0) {
    if (bVar1 == 9) {
      iVar6 = FUN_08002484();
      goto LAB_08001982;
    }
    if (bVar1 != 5) {
      if (bVar1 == 3) {
        if ((pbVar5[3] == 1) && (*(short *)(pbVar5 + 4) == 0)) {
          iVar6 = FUN_080024bc();
          goto LAB_08001982;
        }
      }
      else if ((((bVar1 == 1) && (pbVar5[3] == 1)) && (*(short *)(pbVar5 + 4) == 0)) &&
              ((int)((uint)pbVar5[9] << 0x1a) < 0)) goto LAB_08001978;
      goto LAB_08001984;
    }
    if (((pbVar5[3] < 0x80) && (pbVar5[2] == 0)) && (*(short *)(pbVar5 + 4) == 0)) {
      uVar7 = (uint)pbVar5[10];
      goto LAB_08001992;
    }
LAB_08001994:
    uVar4 = 8;
  }
  else {
    bVar3 = *pbVar5 & 0x7f;
    if (bVar3 == 1) {
      if (bVar1 == 0xb) {
        iVar6 = FUN_08002568();
        goto LAB_08001982;
      }
LAB_08001984:
      uVar7 = (**(code **)(*DAT_080019c0 + 0x14))(bVar1);
      if (uVar7 == 3) {
        uVar4 = 9;
        goto LAB_080019b4;
      }
LAB_08001992:
      if (uVar7 != 0) goto LAB_08001994;
    }
    else {
      if (bVar3 != 2) goto LAB_08001984;
      if (bVar1 == 1) {
LAB_08001978:
        iVar6 = FUN_08002288();
      }
      else {
        if (bVar1 != 3) goto LAB_08001984;
        iVar6 = FUN_080024e0();
      }
LAB_08001982:
      if (iVar6 != 0) goto LAB_08001984;
    }
    uVar4 = 6;
    *(undefined4 *)(DAT_080019c8 + ((uint)(*DAT_080019c4 << 0x10) >> 0xf) + 4) = 0;
    *DAT_080019cc = 0x30;
  }
LAB_080019b4:
  *(undefined *)(*piVar2 + 8) = uVar4;
  return;
}

