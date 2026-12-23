
void FUN_08002a3c(void)

{
  undefined4 uVar1;
  undefined4 uVar2;
  undefined4 local_30;
  undefined2 local_2c;
  undefined2 local_2a;
  undefined2 local_28;
  undefined2 local_26;
  undefined2 local_24;
  short local_20;
  undefined local_1e;
  undefined local_1d;
  undefined local_1c;
  undefined local_1b;
  undefined local_1a;
  undefined local_19;
  
  uVar1 = DAT_08002b20;
  local_20 = 0x400;
  local_1d = 0x48;
  FUN_0800121c(DAT_08002b20,&local_20);
  local_20 = 8;
  FUN_0800121c(uVar1,&local_20);
  local_20 = (short)((int)uVar1 >> 0x15);
  local_1e = 1;
  local_1d = 0x18;
  FUN_0800121c(uVar1,&local_20);
  local_20 = 4;
  FUN_0800121c(uVar1,&local_20);
  uVar1 = DAT_08002b24;
  local_2c = 0;
  local_2a = 0;
  local_28 = 0;
  local_24 = 0;
  local_26 = 0xc;
  local_30 = 0xe100;
  FUN_08002c78(DAT_08002b24,&local_30);
  uVar2 = DAT_08002b28;
  local_30 = 0xe100;
  FUN_08002c78(DAT_08002b28,&local_30);
  FUN_08002c48(uVar1,0x525,1);
  FUN_08002c48(uVar2,0x525,1);
  FUN_08002be8(uVar1,1);
  FUN_08002be8(uVar2,1);
  local_1c = 0x25;
  local_1b = 1;
  local_1a = 1;
  local_19 = 1;
  FUN_08001750(&local_1c);
  local_1c = 0x26;
  local_1b = 1;
  local_1a = 1;
  local_19 = 1;
  FUN_08001750(&local_1c);
  return;
}

