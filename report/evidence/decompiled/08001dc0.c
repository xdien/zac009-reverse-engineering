
void FUN_08001dc0(undefined4 param_1)

{
  byte *pbVar1;
  byte bVar2;
  
  pbVar1 = DAT_08001df4;
  bVar2 = *DAT_08001df4 & 0xfb | 2;
  *DAT_08001df4 = bVar2;
  FUN_08001498(bVar2,param_1);
  FUN_08000e52();
  bVar2 = *pbVar1 & 0xf9;
  *pbVar1 = bVar2;
  FUN_08001498(bVar2,param_1);
  FUN_08000e52();
  return;
}

