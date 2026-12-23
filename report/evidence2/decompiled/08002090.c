
void FUN_08002090(void)

{
  undefined4 uVar1;
  undefined4 uVar2;
  undefined4 in_r3;
  undefined4 local_18;
  
  local_18 = in_r3;
  FUN_080017b4(0x500);
  FUN_08001af0(0x3d,1);
  FUN_08001af0(0x4000);
  FUN_08001ad8(0x20000);
  FUN_08001ad8(1);
  FUN_080012c0(DAT_08002144,1);
  uVar1 = DAT_08002148;
  local_18 = 0x10020014;
  FUN_0800121c(DAT_08002148,&local_18);
  FUN_08001326(uVar1,0x10);
  FUN_08001326(uVar1,4);
  uVar2 = DAT_0800214c;
  local_18 = 0x10020100;
  FUN_0800121c(DAT_0800214c,&local_18);
  FUN_08001326(uVar2,0x100);
  *DAT_08002150 = 1;
  FUN_08000e5e(0x14);
  FUN_08002744();
  FUN_08001474();
  *DAT_08002154 = 0xff;
  FUN_08001498(0xff,0);
  FUN_08001694();
  FUN_08002d4c();
  FUN_08002a3c();
  FUN_0800132a(uVar1,0x10);
  return;
}

