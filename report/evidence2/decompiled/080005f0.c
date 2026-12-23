
longlong FUN_080005f0(undefined4 param_1,undefined4 param_2,uint param_3)

{
  undefined4 *puVar1;
  int extraout_r1;
  undefined4 *puVar2;
  
  puVar1 = puRam08000610;
  for (puVar2 = puRam0800060c; puVar2 < puVar1; puVar2 = puVar2 + 4) {
    param_3 = puVar2[2];
    (*(code *)puVar2[3])(*puVar2,puVar2[1]);
  }
  thunk_FUN_08003bec();
  if (0x1f < (int)param_3) {
    return (ulonglong)(uint)(0 << (param_3 - 0x20 & 0xff)) << 0x20;
  }
  return CONCAT44(extraout_r1 << (param_3 & 0xff) | 0U >> (0x20 - param_3 & 0xff),
                  0 << (param_3 & 0xff));
}

