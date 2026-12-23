
void FUN_08000cb4(void)

{
  byte bVar1;
  ushort uVar2;
  int *piVar3;
  int *piVar4;
  byte *pbVar5;
  uint uVar6;
  int iVar7;
  code *pcVar8;
  uint uVar9;
  undefined4 in_r3;
  
  piVar4 = DAT_08000e30;
  piVar3 = DAT_08000e2c;
  pbVar5 = (byte *)*DAT_08000e2c;
  iVar7 = *DAT_08000e30;
  bVar1 = pbVar5[1];
  if (bVar1 == 6) {
    if ((*pbVar5 & 0x7f) == 0) {
      bVar1 = pbVar5[2];
      if (bVar1 == 1) {
        pcVar8 = *(code **)(iVar7 + 0x1c);
      }
      else if (bVar1 == 2) {
        pcVar8 = *(code **)(iVar7 + 0x20);
      }
      else {
        if (bVar1 != 3) goto LAB_08000dac;
        pcVar8 = *(code **)(iVar7 + 0x24);
      }
      goto LAB_08000d9c;
    }
  }
  else if (bVar1 == 0) {
    if (((*(short *)(pbVar5 + 2) == 0) && (*(short *)(pbVar5 + 6) == 2)) && (pbVar5[4] == 0)) {
      uVar9 = (uint)*pbVar5 << 0x19;
      pcVar8 = DAT_08000e34;
      if ((uVar9 == 0) && (uVar9 = (uint)*(ushort *)(pbVar5 + 4), uVar9 == 0)) goto LAB_08000d9c;
      uVar6 = *pbVar5 & 0x7f;
      if (uVar6 == 1) {
        iVar7 = (**(code **)(iVar7 + 0x18))(pbVar5[5],0,*(code **)(iVar7 + 0x18),uVar9,in_r3);
        if ((iVar7 == 0) && (pcVar8 = DAT_08000e34, *(char *)(*piVar3 + 10) != '\0'))
        goto LAB_08000d9c;
      }
      else if (uVar6 == 2) {
        bVar1 = pbVar5[5];
        uVar9 = bVar1 & 0xf;
        iVar7 = *(int *)(DAT_08000e38 + uVar9 * 4 + 0xc00);
        if ((int)((uint)bVar1 << 0x18) < 0) {
          iVar7 = ((uint)(iVar7 << 0x1a) >> 0x1e) << 4;
        }
        else {
          iVar7 = ((uint)(iVar7 << 0x12) >> 0x1e) << 0xc;
        }
        if (((uVar9 < *DAT_08000e3c) && ((bVar1 & 0x70) == 0)) && (iVar7 != 0)) goto LAB_08000d9c;
      }
    }
  }
  else if (bVar1 == 8) {
    pcVar8 = DAT_08000e40;
    if ((*pbVar5 & 0x7f) == 0) goto LAB_08000d9c;
  }
  else if (((((bVar1 == 10) && ((*pbVar5 & 0x7f) == 1)) &&
            ((pbVar5[10] != 0 && ((*(short *)(pbVar5 + 2) == 0 && (pbVar5[4] == 0)))))) &&
           (*(short *)(pbVar5 + 6) == 1)) &&
          (iVar7 = (**(code **)(iVar7 + 0x18))(pbVar5[5],0), pcVar8 = DAT_08000e44, iVar7 == 0)) {
LAB_08000d9c:
    if (pcVar8 != (code *)0x0) {
      iVar7 = *piVar3;
      *(undefined2 *)(iVar7 + 0x12) = 0;
      *(code **)(iVar7 + 0x18) = pcVar8;
      (*pcVar8)(0);
      iVar7 = 0;
      goto LAB_08000dba;
    }
  }
LAB_08000dac:
  iVar7 = (**(code **)(*piVar4 + 0x10))(*(undefined *)(*piVar3 + 1));
  if (iVar7 == 3) {
    *(undefined *)(*piVar3 + 8) = 9;
    return;
  }
LAB_08000dba:
  pbVar5 = (byte *)*piVar3;
  uVar9 = (uint)*(ushort *)(pbVar5 + 0x10);
  if (uVar9 == 0xffff) {
    pbVar5[8] = 9;
    return;
  }
  if ((iVar7 != 2) && (uVar9 != 0)) {
    if (-1 < (int)((uint)*pbVar5 << 0x18)) {
      pbVar5[8] = 3;
      *DAT_08000e4c = 0x3000;
      return;
    }
    uVar2 = *(ushort *)(pbVar5 + 6);
    if (uVar2 < uVar9) {
      *(ushort *)(pbVar5 + 0x10) = uVar2;
    }
    else if (uVar9 < uVar2) {
      uVar6 = (uint)*(byte *)(*piVar4 + 0x2c);
      if (uVar9 < uVar6) {
        *DAT_08000e48 = 0;
      }
      else if (uVar9 == uVar6 * (uVar9 / uVar6)) {
        *DAT_08000e48 = 1;
      }
    }
    *(ushort *)(pbVar5 + 0x14) = (ushort)*(byte *)(*piVar4 + 0x2c);
    FUN_08000b5c();
    return;
  }
  pbVar5[8] = 8;
  return;
}

