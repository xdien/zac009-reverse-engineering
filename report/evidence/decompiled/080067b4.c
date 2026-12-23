
void FUN_080067b4(void)

{
  undefined4 *extraout_r1;
  undefined4 *extraout_r1_00;
  undefined4 uVar1;
  
  uVar1 = 0x40;
  *DAT_080067dc = 0x40;
  FUN_08006b54();
  *extraout_r1 = 0x80;
  FUN_08006b54();
  DAT_080067dc[-1] = uVar1;
  FUN_08006b54();
  *extraout_r1_00 = uVar1;
  FUN_08006b54();
  return;
}

