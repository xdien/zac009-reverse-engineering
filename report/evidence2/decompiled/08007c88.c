
void FUN_08007c88(uint param_1,int param_2)

{
  if (param_2 != 0) {
    *(uint *)(DAT_08007ca0 + 0x1c) = *(uint *)(DAT_08007ca0 + 0x1c) | param_1;
    return;
  }
  *(uint *)(DAT_08007ca0 + 0x1c) = *(uint *)(DAT_08007ca0 + 0x1c) & ~param_1;
  return;
}

