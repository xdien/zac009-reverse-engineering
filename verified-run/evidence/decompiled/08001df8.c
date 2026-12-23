
void FUN_08001df8(undefined4 param_1)

{
  byte *pbVar1;
  byte bVar2;
  
  pbVar1 = DAT_08001e2c;
  bVar2 = *DAT_08001e2c;
  *DAT_08001e2c = bVar2 | 6;
  FUN_08001498(bVar2 | 6,param_1);
  FUN_08000e52();
  bVar2 = *pbVar1 & 0xfd | 4;
  *pbVar1 = bVar2;
  FUN_08001498(bVar2,param_1);
  FUN_08000e52();
  return;
}

