
int FUN_080011f8(int param_1)

{
  int iVar1;
  
  iVar1 = FUN_08001158();
  while (iVar1 == 1) {
    if (param_1 == 0) goto LAB_08001212;
    iVar1 = FUN_08001158();
    param_1 = param_1 + -1;
  }
  if (param_1 == 0) {
LAB_08001212:
    iVar1 = 5;
  }
  return iVar1;
}

