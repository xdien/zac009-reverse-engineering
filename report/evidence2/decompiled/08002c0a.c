
undefined4 FUN_08002c0a(ushort *param_1,uint param_2)

{
  uint uVar1;
  undefined4 uVar2;
  
  uVar2 = 0;
  uVar1 = (param_2 << 0x18) >> 0x1d;
  if (uVar1 == 1) {
    uVar1 = (uint)param_1[6];
  }
  else if (uVar1 == 2) {
    uVar1 = (uint)param_1[8];
  }
  else {
    uVar1 = (uint)param_1[10];
  }
  if (((uVar1 & 1 << (param_2 & 0x1f)) != 0) && (((uint)*param_1 & 1 << (param_2 >> 8 & 0xff)) != 0)
     ) {
    uVar2 = 1;
  }
  return uVar2;
}

