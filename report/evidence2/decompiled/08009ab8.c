
void FUN_08009ab8(void)

{
  undefined4 uVar1;
  undefined4 uVar2;
  undefined4 uVar3;
  undefined local_30;
  undefined local_2f;
  undefined local_2e;
  undefined local_2d;
  undefined4 local_2c;
  undefined2 local_28;
  undefined2 local_26;
  undefined2 local_24;
  undefined2 local_22;
  undefined2 local_20;
  undefined2 local_1c;
  undefined local_1a;
  undefined local_19;
  
  uVar1 = DAT_08009bf0;
  local_1c = 0x400;
  local_19 = 0x48;
  FUN_0800658c(DAT_08009bf0,&local_1c);
  local_1c = 8;
  FUN_0800658c(uVar1,&local_1c);
  uVar2 = DAT_08009bf4;
  local_1c = 0x800;
  FUN_0800658c(DAT_08009bf4,&local_1c);
  local_1c = 0x200;
  local_1a = 1;
  local_19 = 0x18;
  FUN_0800658c(uVar1,&local_1c);
  local_1c = 4;
  FUN_0800658c(uVar1,&local_1c);
  local_1c = 0x400;
  FUN_0800658c(uVar2,&local_1c);
  uVar1 = DAT_08009bf8;
  local_28 = 0;
  local_26 = 0;
  local_24 = 0;
  local_20 = 0;
  local_22 = 0xc;
  local_2c = 0xe100;
  FUN_08009da0(DAT_08009bf8,&local_2c);
  uVar2 = DAT_08009bfc;
  local_2c = 0xe100;
  FUN_08009da0(DAT_08009bfc,&local_2c);
  uVar3 = DAT_08009c00;
  local_2c = 0xe100;
  FUN_08009da0(DAT_08009c00,&local_2c);
  FUN_08009d6a(uVar1,0x525,1);
  FUN_08009d6a(uVar2,0x525,1);
  FUN_08009d6a(uVar3,0x525,1);
  FUN_08009d04(uVar1,1);
  FUN_08009d04(uVar2,1);
  FUN_08009d04(uVar3,1);
  local_30 = 0x25;
  local_2f = 1;
  local_2e = 1;
  local_2d = 1;
  FUN_080079cc(&local_30);
  local_30 = 0x26;
  local_2f = 1;
  local_2e = 1;
  local_2d = 1;
  FUN_080079cc(&local_30);
  local_30 = 0x27;
  local_2f = 1;
  local_2e = 1;
  local_2d = 1;
  FUN_080079cc(&local_30);
  return;
}

