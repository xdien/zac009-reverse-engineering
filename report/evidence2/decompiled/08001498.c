
void FUN_08001498(uint param_1,uint param_2)

{
  undefined4 uVar1;
  byte bVar2;
  
  uVar1 = DAT_08001544;
  FUN_0800132e(DAT_08001544,0x1000,0);
  bVar2 = 0;
  do {
    FUN_0800132e(uVar1,0x800,0);
    FUN_0800132e(uVar1,0x400,(int)(param_1 << 0x18) < 0);
    param_1 = (param_1 << 0x19) >> 0x18;
    FUN_0800132e(uVar1,0x800,1);
    bVar2 = bVar2 + 1;
  } while (bVar2 < 8);
  bVar2 = 0;
  do {
    FUN_0800132e(uVar1,0x800,0);
    FUN_0800132e(uVar1,0x400,(int)(param_2 << 0x18) < 0);
    param_2 = (param_2 << 0x19) >> 0x18;
    FUN_0800132e(uVar1,0x800,1);
    bVar2 = bVar2 + 1;
  } while (bVar2 < 8);
  FUN_0800132e(uVar1,0x1000,1);
  FUN_0800132e(uVar1,0x1000,0);
  return;
}

