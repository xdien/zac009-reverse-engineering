
void FUN_08006adc(void)

{
  undefined4 *extraout_r1;
  undefined4 *extraout_r1_00;
  undefined4 uVar1;
  undefined4 uVar2;
  
  uVar2 = 0x40;
  *DAT_08006b04 = 0x40;
  FUN_08006b54();
  uVar1 = 0x80;
  *extraout_r1 = 0x80;
  FUN_08006b54();
  DAT_08006b04[-1] = uVar2;
  FUN_08006b54();
  *extraout_r1_00 = uVar1;
  FUN_08006b54();
  return;
}

