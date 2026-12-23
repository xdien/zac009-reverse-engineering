
undefined8 FUN_08009744(undefined4 param_1,undefined4 param_2,undefined4 param_3,undefined4 param_4)

{
  undefined local_18;
  undefined local_17;
  undefined local_16;
  undefined local_15;
  undefined2 local_14;
  undefined2 local_12;
  undefined4 local_10;
  undefined4 uStack_c;
  
  local_18 = (undefined)param_1;
  local_17 = (undefined)((uint)param_1 >> 8);
  local_16 = (undefined)((uint)param_1 >> 0x10);
  local_15 = (undefined)((uint)param_1 >> 0x18);
  local_14 = 0xe0f;
  local_10 = 0x14;
  local_12 = 0;
  uStack_c = param_4;
  FUN_080096a8(0x40000000,&local_14);
  FUN_08009662(0x40000000,1);
  FUN_08009692(0x40000000,2,1);
  FUN_0800965c(0x40000000,2);
  local_18 = 0x1c;
  local_17 = 2;
  local_16 = 2;
  local_15 = 1;
  FUN_080079cc(&local_18);
  return CONCAT26(local_12,CONCAT24(local_14,CONCAT13(local_15,CONCAT12(local_16,CONCAT11(local_17,
                                                  local_18)))));
}

