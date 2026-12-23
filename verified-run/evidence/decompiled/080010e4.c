
undefined4 FUN_080010e4(uint param_1)

{
  undefined4 uVar1;
  
  uVar1 = 0;
  if (((DAT_08001100[5] & param_1) != 0) && ((*DAT_08001100 & param_1) != 0)) {
    uVar1 = 1;
  }
  return uVar1;
}

