
undefined4 FUN_080069a0(undefined *param_1,uint param_2,uint param_3)

{
  undefined uVar1;
  int iVar2;
  
  iVar2 = FUN_08006aa4();
  if (iVar2 == 0) {
    return 0;
  }
  FUN_08006a68(0xa0);
  iVar2 = FUN_08006b08();
  if (iVar2 != 0) {
    FUN_08006a68(param_3 >> 8);
    FUN_08006b08();
    FUN_08006a68(param_3 & 0xff);
    FUN_08006b08();
    FUN_08006aa4();
    FUN_08006a68(0xa1);
    FUN_08006b08();
    for (; param_2 != 0; param_2 = param_2 - 1 & 0xffff) {
      uVar1 = FUN_08006a28();
      *param_1 = uVar1;
      if (param_2 == 1) {
        FUN_08006878();
      }
      else {
        FUN_080067b4();
      }
      param_1 = param_1 + 1;
    }
    FUN_08006adc();
    return 1;
  }
  FUN_08006adc();
  return 0;
}

