
void FUN_08000b5c(void)

{
  ushort uVar1;
  int *piVar2;
  undefined2 *puVar3;
  char *pcVar4;
  undefined4 uVar5;
  undefined4 uVar6;
  int iVar7;
  ushort uVar8;
  undefined uVar9;
  
  pcVar4 = DAT_08000c00;
  puVar3 = DAT_08000bfc;
  piVar2 = DAT_08000bf8;
  iVar7 = *DAT_08000bf8;
  uVar1 = *(ushort *)(iVar7 + 0x10);
  if ((uVar1 == 0) && (*(char *)(iVar7 + 8) == '\x04')) {
    if (*DAT_08000c00 == '\x01') {
      *(undefined4 *)(DAT_08000c08 + ((uint)(*DAT_08000c04 << 0x10) >> 0xf) + 4) = 0;
      *puVar3 = 0x30;
      *pcVar4 = '\0';
      uVar9 = 4;
    }
    else {
      uVar9 = 7;
      *DAT_08000bfc = 0x10;
    }
  }
  else {
    uVar8 = *(ushort *)(iVar7 + 0x14);
    if (uVar8 < uVar1) {
      uVar9 = 2;
    }
    else {
      uVar9 = 4;
    }
    if (uVar1 < uVar8) {
      uVar8 = uVar1;
    }
    uVar5 = (**(code **)(iVar7 + 0x18))(uVar8);
    uVar6 = FUN_08001358(0);
    FUN_08002f2c(uVar5,uVar6,uVar8);
    FUN_08001f5c(0,uVar8);
    *(short *)(iVar7 + 0x10) = *(short *)(iVar7 + 0x10) - uVar8;
    *(ushort *)(iVar7 + 0x12) = *(short *)(iVar7 + 0x12) + uVar8;
    *puVar3 = 0x30;
    *DAT_08000c0c = 0x3000;
  }
  *(undefined *)(*piVar2 + 8) = uVar9;
  return;
}

