
uint FUN_08006a28(void)

{
  undefined4 *puVar1;
  uint uVar2;
  uint extraout_r1;
  uint uVar3;
  undefined4 uVar4;
  undefined4 *puVar5;
  int *piVar6;
  bool bVar7;
  
  puVar1 = DAT_08006a64;
  uVar3 = 8;
  uVar2 = 0;
  *DAT_08006a64 = 0x80;
  uVar4 = 0x40;
  puVar5 = puVar1 + 1;
  piVar6 = DAT_08006a64 + -2;
  while (bVar7 = uVar3 != 0, uVar3 = uVar3 - 1 & 0xff, bVar7) {
    *puVar5 = uVar4;
    FUN_08006b54(uVar2 << 0x19,(uVar2 << 0x19) >> 0x18);
    *puVar1 = uVar4;
    FUN_08006b54();
    uVar2 = extraout_r1;
    if (*piVar6 << 0x18 < 0) {
      uVar2 = extraout_r1 | 1;
    }
  }
  *puVar5 = uVar4;
  return uVar2;
}

