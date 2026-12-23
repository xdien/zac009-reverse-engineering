
undefined4 FUN_080067e0(undefined *param_1,uint param_2,uint param_3)

{
  int iVar1;
  bool bVar2;
  
  iVar1 = FUN_08006aa4();
  if (iVar1 == 0) {
    return 0;
  }
  FUN_08006a68(0xa0);
  iVar1 = FUN_08006b08();
  if (iVar1 != 0) {
    FUN_08006a68(param_3 >> 8);
    FUN_08006b08();
    FUN_08006a68(param_3 & 0xff);
    FUN_08006b08();
    while (bVar2 = param_2 != 0, param_2 = param_2 - 1 & 0xffff, bVar2) {
      FUN_08006a68(*param_1);
      FUN_08006b08();
      param_1 = param_1 + 1;
    }
    FUN_08006adc();
    FUN_0800c194(10);
    return 1;
  }
  FUN_08006adc();
  return 0;
}

