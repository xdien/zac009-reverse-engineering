
void FUN_08009692(int param_1,ushort param_2,int param_3)

{
  if (param_3 != 0) {
    *(ushort *)(param_1 + 0xc) = *(ushort *)(param_1 + 0xc) | param_2;
    return;
  }
  *(ushort *)(param_1 + 0xc) = *(ushort *)(param_1 + 0xc) & ~param_2;
  return;
}

