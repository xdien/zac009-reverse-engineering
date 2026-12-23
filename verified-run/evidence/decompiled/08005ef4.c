
void FUN_08005ef4(void)

{
  ushort uVar1;
  int *piVar2;
  undefined2 *puVar3;
  undefined4 uVar4;
  undefined4 uVar5;
  int iVar6;
  ushort *puVar7;
  ushort uVar8;
  
  piVar2 = DAT_08005f80;
  iVar6 = *DAT_08005f80;
  puVar7 = (ushort *)(iVar6 + 0x10);
  uVar1 = *puVar7;
  if ((*(code **)(iVar6 + 0x18) != (code *)0x0) && (uVar1 != 0)) {
    uVar8 = *(ushort *)(iVar6 + 0x14);
    if (uVar1 < *(ushort *)(iVar6 + 0x14)) {
      uVar8 = uVar1;
    }
    uVar4 = (**(code **)(iVar6 + 0x18))(uVar8);
    *puVar7 = *puVar7 - uVar8;
    *(ushort *)(iVar6 + 0x12) = *(short *)(iVar6 + 0x12) + uVar8;
    uVar5 = FUN_080066ac(0);
    FUN_08007ba0(uVar4,uVar5,uVar8);
  }
  puVar3 = DAT_08005f84;
  if (*puVar7 != 0) {
    *DAT_08005f88 = 0x3000;
    FUN_08008b84(0);
    *puVar3 = 0x30;
  }
  if (*puVar7 < *(ushort *)(iVar6 + 0x14)) {
    if (*puVar7 == 0) {
      *(undefined *)(*piVar2 + 8) = 6;
      *(undefined4 *)(DAT_08005f90 + ((*DAT_08005f8c & 0xffff) + 2) * 2) = 0;
      *puVar3 = 0x30;
    }
    else {
      *(undefined *)(*piVar2 + 8) = 5;
    }
  }
  else {
    *(undefined *)(*piVar2 + 8) = 3;
  }
  return;
}

