
void FUN_08005642(undefined4 param_1,uint param_2)

{
  uint uVar1;
  uint uVar2;
  
  uVar2 = (param_2 << 1) >> 0x15;
  uVar1 = param_2 & 0xfffff | 0x100000;
  if (uVar2 < 0x3ff) {
    return;
  }
  if (uVar2 < 0x434) {
    FUN_080056c0(param_1,uVar1,-(uVar2 - 0x433));
    return;
  }
  FUN_0800554a(param_1,uVar1);
  return;
}

