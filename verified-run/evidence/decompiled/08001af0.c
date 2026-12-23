
void FUN_08001af0(uint param_1,int param_2)

{
  if (param_2 == 0) {
    param_1 = *(uint *)(DAT_08001b04 + 0x18) & ~param_1;
  }
  else {
    param_1 = *(uint *)(DAT_08001b04 + 0x18) | param_1;
  }
  *(uint *)(DAT_08001b04 + 0x18) = param_1;
  return;
}

