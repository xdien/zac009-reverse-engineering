
undefined4 FUN_0800267e(int param_1,ushort param_2)

{
  undefined4 uVar1;
  
  uVar1 = 0;
  if (((*(ushort *)(param_1 + 0x10) & param_2) != 0) &&
     ((*(ushort *)(param_1 + 0xc) & param_2) != 0)) {
    uVar1 = 1;
  }
  return uVar1;
}

