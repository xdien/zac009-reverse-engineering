
undefined4 FUN_08006434(uint param_1)

{
  undefined4 uVar1;
  
  uVar1 = 0;
  if (((DAT_08006450[5] & param_1) != 0) && ((*DAT_08006450 & param_1) != 0)) {
    uVar1 = 1;
  }
  return uVar1;
}

