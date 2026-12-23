
undefined4 FUN_08006b08(void)

{
  undefined4 extraout_r1;
  undefined4 extraout_r1_00;
  undefined4 *puVar1;
  undefined4 *puVar2;
  
  puVar1 = DAT_08006b44;
  *DAT_08006b44 = 0x40;
  FUN_08006b54();
  puVar2 = DAT_08006b44 + -1;
  *puVar2 = 0x80;
  FUN_08006b54();
  *puVar2 = extraout_r1;
  FUN_08006b54();
  if ((int)(DAT_08006b44[-3] << 0x18) < 0) {
    *puVar1 = extraout_r1_00;
    FUN_08006b54();
    return 0;
  }
  *puVar1 = extraout_r1_00;
  FUN_08006b54();
  return 1;
}

