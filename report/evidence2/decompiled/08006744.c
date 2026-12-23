
void FUN_08006744(void)

{
  int iVar1;
  
  iVar1 = DAT_08006774[1];
  if (DAT_08006774[2] + *DAT_08006774 != 0) {
    FUN_08007054(DAT_08006774[2] + *DAT_08006774,DAT_08006778,8);
    FUN_08007054(iVar1,DAT_08006778 + 0x10,4);
    return;
  }
  return;
}

