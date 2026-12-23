
void FUN_08009662(ushort *param_1,int param_2)

{
  if (param_2 != 0) {
    *param_1 = *param_1 | 1;
    return;
  }
  *param_1 = *param_1 & 0xfffe;
  return;
}

