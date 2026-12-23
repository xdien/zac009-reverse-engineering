
int FUN_0800656c(int param_1)

{
  int iVar1;
  
  iVar1 = FUN_080064ac();
  for (; (iVar1 == 1 && (param_1 != 0)); param_1 = param_1 + -1) {
    iVar1 = FUN_080064ac();
  }
  if (param_1 == 0) {
    iVar1 = 5;
  }
  return iVar1;
}

