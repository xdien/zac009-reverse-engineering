
void FUN_08007ca4(uint param_1,int param_2)

{
  if (param_2 != 0) {
    *(uint *)(DAT_08007cbc + 0x18) = *(uint *)(DAT_08007cbc + 0x18) | param_1;
    return;
  }
  *(uint *)(DAT_08007cbc + 0x18) = *(uint *)(DAT_08007cbc + 0x18) & ~param_1;
  return;
}

