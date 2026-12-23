
undefined4 FUN_08006aa4(void)

{
  undefined4 extraout_r1;
  undefined4 extraout_r1_00;
  undefined4 *puVar1;
  int *piVar2;
  
  puVar1 = DAT_08006ad8;
  *DAT_08006ad8 = 0x80;
  *puVar1 = 0x40;
  FUN_08006b54();
  piVar2 = DAT_08006ad8 + -2;
  puVar1 = DAT_08006ad8 + 1;
  *puVar1 = extraout_r1;
  FUN_08006b54(*piVar2);
  if (*piVar2 << 0x18 < 0) {
    return 0;
  }
  *puVar1 = extraout_r1_00;
  FUN_08006b54();
  return 1;
}

