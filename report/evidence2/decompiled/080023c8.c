
int FUN_080023c8(int param_1)

{
  int *piVar1;
  
  piVar1 = DAT_080023e8;
  if (param_1 != 0) {
    (**(code **)(*DAT_080023ec + 8))();
    return *piVar1 + 0xc;
  }
  *(undefined2 *)(*DAT_080023e8 + 0x10) = 1;
  return 0;
}

