
void FUN_08005e3c(void)

{
  ushort uVar1;
  int *piVar2;
  undefined2 *puVar3;
  char *pcVar4;
  undefined4 uVar5;
  undefined4 uVar6;
  int iVar7;
  ushort uVar8;
  ushort *puVar9;
  undefined uVar10;
  
  pcVar4 = DAT_08005ee4;
  puVar3 = DAT_08005ee0;
  piVar2 = DAT_08005edc;
  iVar7 = *DAT_08005edc;
  puVar9 = (ushort *)(iVar7 + 0x10);
  uVar1 = *puVar9;
  if ((uVar1 == 0) && (*(char *)(iVar7 + 8) == '\x04')) {
    if (*DAT_08005ee4 == '\x01') {
      *(undefined4 *)(DAT_08005eec + ((*DAT_08005ee8 & 0xffff) + 2) * 2) = 0;
      *puVar3 = 0x30;
      *pcVar4 = '\0';
      uVar10 = 4;
    }
    else {
      uVar10 = 7;
      *DAT_08005ee0 = 0x10;
    }
  }
  else {
    uVar8 = *(ushort *)(iVar7 + 0x14);
    if (uVar8 < uVar1) {
      uVar10 = 2;
    }
    else {
      uVar10 = 4;
    }
    if (uVar1 < uVar8) {
      uVar8 = uVar1;
    }
    uVar5 = (**(code **)(iVar7 + 0x18))(uVar8);
    uVar6 = FUN_080066cc(0);
    FUN_0800a174(uVar5,uVar6,uVar8);
    FUN_08008b84(0,uVar8);
    *puVar9 = *puVar9 - uVar8;
    *(ushort *)(iVar7 + 0x12) = *(short *)(iVar7 + 0x12) + uVar8;
    *puVar3 = 0x30;
    *DAT_08005ef0 = 0x3000;
  }
  *(undefined *)(*piVar2 + 8) = uVar10;
  return;
}

