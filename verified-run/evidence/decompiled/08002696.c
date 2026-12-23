
void FUN_08002696(int param_1,ushort param_2,int param_3)

{
  if (param_3 == 0) {
    param_2 = *(ushort *)(param_1 + 0xc) & ~param_2;
  }
  else {
    param_2 = *(ushort *)(param_1 + 0xc) | param_2;
  }
  *(ushort *)(param_1 + 0xc) = param_2;
  return;
}

