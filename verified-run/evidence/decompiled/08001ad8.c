
void FUN_08001ad8(uint param_1,int param_2)

{
  if (param_2 == 0) {
    param_1 = *(uint *)(DAT_08001aec + 0x1c) & ~param_1;
  }
  else {
    param_1 = *(uint *)(DAT_08001aec + 0x1c) | param_1;
  }
  *(uint *)(DAT_08001aec + 0x1c) = param_1;
  return;
}

