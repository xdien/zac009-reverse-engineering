
int FUN_0800928c(int param_1)

{
  int *piVar1;
  
  piVar1 = DAT_080092ac;
  if (param_1 != 0) {
    (**(code **)(*DAT_080092b0 + 8))();
    return *piVar1 + 0xc;
  }
  *(undefined2 *)(*DAT_080092ac + 0x10) = 1;
  return 0;
}

