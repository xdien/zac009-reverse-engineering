
void FUN_080016f6(uint param_1,char *param_2)

{
  FUN_0800090c();
  FUN_08001dc0(param_1 | 0x80);
  while( true ) {
    FUN_08000e52();
    if (*param_2 == '\0') break;
    param_2 = param_2 + 1;
    FUN_08001df8();
  }
  FUN_08001dc0(2);
  FUN_08000e5e(2);
  return;
}

