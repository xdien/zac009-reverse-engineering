
int FUN_08009244(int param_1)

{
  int *piVar1;
  
  piVar1 = DAT_08009264;
  if (param_1 != 0) {
    (**(code **)*DAT_08009268)();
    return *piVar1 + 10;
  }
  *(undefined2 *)(*DAT_08009264 + 0x10) = 1;
  return 0;
}

