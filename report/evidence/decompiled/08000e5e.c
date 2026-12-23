
void FUN_08000e5e(uint param_1)

{
  ushort uVar1;
  
  for (; param_1 != 0; param_1 = param_1 - 1 & 0xffff) {
    uVar1 = 0;
    do {
      uVar1 = uVar1 + 1;
    } while (uVar1 < 10000);
  }
  return;
}

