
void FUN_08005f94(void)

{
  byte bVar1;
  ushort uVar2;
  int *piVar3;
  int *piVar4;
  byte *pbVar5;
  uint uVar6;
  int iVar7;
  uint uVar8;
  undefined4 in_r3;
  code *pcVar9;
  code *pcVar10;
  
  piVar4 = DAT_0800612c;
  piVar3 = DAT_08006128;
  pbVar5 = (byte *)*DAT_08006128;
  bVar1 = pbVar5[1];
  pcVar9 = (code *)0x0;
  iVar7 = *DAT_0800612c;
  pcVar10 = pcVar9;
  if (bVar1 == 6) {
    if ((*pbVar5 & 0x7f) == 0) {
      bVar1 = pbVar5[2];
      if (bVar1 == 1) {
        pcVar10 = *(code **)(iVar7 + 0x1c);
      }
      else if (bVar1 == 2) {
        pcVar10 = *(code **)(iVar7 + 0x20);
      }
      else if (bVar1 == 3) {
        pcVar10 = *(code **)(iVar7 + 0x24);
      }
    }
  }
  else if ((((bVar1 == 0) && (*(short *)(pbVar5 + 2) == 0)) && (*(short *)(pbVar5 + 6) == 2)) &&
          (pbVar5[4] == 0)) {
    uVar8 = (uint)*pbVar5 << 0x19;
    if ((uVar8 != 0) || (uVar8 = (uint)*(ushort *)(pbVar5 + 4), pcVar10 = DAT_08006130, uVar8 != 0))
    {
      uVar6 = *pbVar5 & 0x7f;
      if (uVar6 == 1) {
        iVar7 = (**(code **)(iVar7 + 0x18))(pbVar5[5],0,*(code **)(iVar7 + 0x18),uVar8,in_r3);
        if ((iVar7 == 0) && (pcVar10 = DAT_08006130, *(char *)(*piVar3 + 10) != '\0'))
        goto LAB_08006086;
      }
      else {
        pcVar10 = pcVar9;
        if (uVar6 != 2) goto LAB_08006086;
        bVar1 = pbVar5[5];
        uVar8 = bVar1 & 0xf;
        if ((int)((uint)bVar1 << 0x18) < 0) {
          iVar7 = ((uint)(*(int *)(DAT_08006134 + uVar8 * 4 + 0xc00) << 0x1a) >> 0x1e) << 4;
        }
        else {
          iVar7 = ((uint)(*(int *)(DAT_08006134 + uVar8 * 4 + 0xc00) << 0x12) >> 0x1e) << 0xc;
        }
        if (*DAT_08006138 <= uVar8) goto LAB_08006086;
        if (((bVar1 & 0x70) == 0) && (iVar7 != 0)) {
          pcVar9 = DAT_08006130;
        }
      }
      pcVar10 = pcVar9;
    }
  }
  else if (bVar1 == 8) {
    if ((*pbVar5 & 0x7f) == 0) {
      pcVar10 = DAT_0800613c;
    }
  }
  else if (((((bVar1 == 10) && ((*pbVar5 & 0x7f) == 1)) &&
            ((pbVar5[10] != 0 && ((*(short *)(pbVar5 + 2) == 0 && (pbVar5[4] == 0)))))) &&
           (*(short *)(pbVar5 + 6) == 1)) &&
          (iVar7 = (**(code **)(iVar7 + 0x18))(pbVar5[5],0), iVar7 == 0)) {
    pcVar10 = DAT_08006140;
  }
LAB_08006086:
  if (pcVar10 == (code *)0x0) {
    iVar7 = (**(code **)(*piVar4 + 0x10))(*(undefined *)(*piVar3 + 1));
    if (iVar7 == 3) {
      *(undefined *)(*piVar3 + 8) = 9;
      return;
    }
  }
  else {
    iVar7 = *piVar3;
    *(undefined2 *)(iVar7 + 0x12) = 0;
    *(code **)(iVar7 + 0x18) = pcVar10;
    (*pcVar10)(0);
    iVar7 = 0;
  }
  pbVar5 = (byte *)*piVar3;
  uVar8 = (uint)*(ushort *)(pbVar5 + 0x10);
  if (uVar8 == 0xffff) {
    pbVar5[8] = 9;
  }
  else if ((iVar7 == 2) || (uVar8 == 0)) {
    pbVar5[8] = 8;
  }
  else {
    if ((int)((uint)*pbVar5 << 0x18) < 0) {
      uVar2 = *(ushort *)(pbVar5 + 6);
      if (uVar2 < uVar8) {
        *(ushort *)(pbVar5 + 0x10) = uVar2;
      }
      else if (uVar8 < uVar2) {
        uVar6 = (uint)*(byte *)(*piVar4 + 0x2c);
        if (uVar8 < uVar6) {
          *DAT_08006144 = 0;
        }
        else if (uVar8 == uVar6 * (uVar8 / uVar6)) {
          *DAT_08006144 = 1;
        }
      }
      *(ushort *)(pbVar5 + 0x14) = (ushort)*(byte *)(*piVar4 + 0x2c);
      FUN_08005e3c();
      return;
    }
    pbVar5[8] = 3;
    *DAT_08006148 = 0x3000;
  }
  return;
}

