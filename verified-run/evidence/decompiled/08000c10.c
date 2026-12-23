
void FUN_08000c10(void)

{
  ushort *puVar1;
  ushort uVar2;
  int *piVar3;
  undefined2 *puVar4;
  undefined uVar5;
  undefined4 uVar6;
  undefined4 uVar7;
  ushort uVar8;
  int iVar9;
  
  puVar4 = DAT_08000ca4;
  piVar3 = DAT_08000ca0;
  iVar9 = *DAT_08000ca0;
  puVar1 = (ushort *)(iVar9 + 0x10);
  uVar2 = *puVar1;
  if (*(code **)(iVar9 + 0x18) != (code *)0x0) {
    if (uVar2 == 0) goto LAB_08000c6a;
    uVar8 = *(ushort *)(iVar9 + 0x14);
    if (uVar2 < *(ushort *)(iVar9 + 0x14)) {
      uVar8 = uVar2;
    }
    uVar6 = (**(code **)(iVar9 + 0x18))(uVar8);
    *puVar1 = *puVar1 - uVar8;
    *(ushort *)(iVar9 + 0x12) = *(short *)(iVar9 + 0x12) + uVar8;
    uVar7 = FUN_08001338(0);
    FUN_08001a18(uVar6,uVar7,uVar8);
  }
  if (*puVar1 != 0) {
    *DAT_08000ca8 = 0x3000;
    FUN_08001f5c(0);
    *puVar4 = 0x30;
  }
LAB_08000c6a:
  if (*puVar1 < *(ushort *)(iVar9 + 0x14)) {
    if (*puVar1 == 0) {
      *(undefined *)(*piVar3 + 8) = 6;
      *(undefined4 *)(DAT_08000cb0 + ((uint)(*DAT_08000cac << 0x10) >> 0xf) + 4) = 0;
      *puVar4 = 0x30;
      return;
    }
    uVar5 = 5;
  }
  else {
    uVar5 = 3;
  }
  *(undefined *)(*piVar3 + 8) = uVar5;
  return;
}

