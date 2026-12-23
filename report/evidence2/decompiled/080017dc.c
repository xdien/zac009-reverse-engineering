
void FUN_080017dc(void)

{
  int *piVar1;
  int *piVar2;
  undefined *puVar3;
  undefined uVar4;
  int iVar5;
  int *piVar6;
  int *piVar7;
  int *piVar8;
  
  piVar1 = DAT_080018ec;
  *DAT_080018ec = *DAT_080018e8;
  piVar1[1] = DAT_080018e8[1];
  piVar2 = DAT_080018f0;
  piVar1[2] = DAT_080018e8[2];
  puVar3 = DAT_080018f4;
  piVar6 = DAT_080018f0;
  piVar7 = DAT_080018f0 + -2;
  piVar8 = DAT_080018f0 + 2;
  if (*piVar2 != 5) {
    if (piVar2[1] != 6) {
      FUN_080011e0();
      FUN_08001110(0x34);
      uVar4 = FUN_0800111c(piVar7);
      *puVar3 = uVar4;
      *(undefined4 *)(puVar3 + 8) = 1;
      *(undefined4 *)(puVar3 + 0xc) = 0;
      uVar4 = FUN_08001190(piVar7,*(undefined4 *)(puVar3 + 8));
      *puVar3 = uVar4;
      uVar4 = FUN_08001190(piVar2 + -1,*(undefined4 *)(puVar3 + 0xc));
      *puVar3 = uVar4;
      uVar4 = FUN_08001190(piVar2,5);
      *puVar3 = uVar4;
      uVar4 = FUN_08001190(piVar2 + 1,6);
      *puVar3 = uVar4;
      iVar5 = (int)piVar2 >> 0x10;
      uVar4 = FUN_08001190(piVar8,piVar1[2] + *piVar1 + ((uint)piVar1[1] >> 1) + 5);
      piVar2 = DAT_080018f8;
      *puVar3 = uVar4;
      piVar6 = piVar6 + 3;
      do {
        uVar4 = FUN_08001190(piVar6,*(undefined4 *)(iVar5 + 0x8000000));
        iVar5 = iVar5 + 4;
        piVar6 = piVar6 + 1;
        *puVar3 = uVar4;
      } while (piVar6 < piVar2);
      FUN_08001180();
    }
  }
  *(int *)(puVar3 + 0x10) = *piVar8;
  if (((uint)piVar1[1] >> 1) + 5 + piVar1[2] + *piVar1 != *(int *)(puVar3 + 0x10)) {
    FUN_080011e0();
    FUN_08001110(0x34);
    uVar4 = FUN_0800111c(DAT_080018f8 + 0x34);
    *puVar3 = uVar4;
    uVar4 = FUN_0800111c(0x8000000);
    *puVar3 = uVar4;
    FUN_08001180();
  }
  *(int *)(puVar3 + 8) = *piVar7;
  *(int *)(puVar3 + 0xc) = DAT_080018f0[-1];
  return;
}

