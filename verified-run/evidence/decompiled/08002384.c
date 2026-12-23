
int FUN_08002384(int param_1)

{
  int *piVar1;
  
  piVar1 = DAT_080023a4;
  if (param_1 != 0) {
    (**(code **)*DAT_080023a8)();
    return *piVar1 + 10;
  }
  *(undefined2 *)(*DAT_080023a4 + 0x10) = 1;
  return 0;
}

