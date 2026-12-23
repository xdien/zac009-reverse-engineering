
void FUN_08006878(void)

{
  undefined4 extraout_r1;
  undefined4 extraout_r1_00;
  undefined4 *puVar1;
  undefined4 *puVar2;
  
  puVar1 = DAT_080068a0;
  *DAT_080068a0 = 0x40;
  FUN_08006b54();
  puVar2 = DAT_080068a0 + -1;
  *puVar2 = 0x80;
  FUN_08006b54();
  *puVar2 = extraout_r1;
  FUN_08006b54();
  *puVar1 = extraout_r1_00;
  FUN_08006b54();
  return;
}

