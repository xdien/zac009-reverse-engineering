
undefined4 FUN_080019d0(undefined4 param_1,undefined4 param_2,undefined4 param_3,undefined4 param_4)

{
  char cVar1;
  int *piVar2;
  undefined uVar3;
  undefined4 unaff_r4;
  undefined4 in_lr;
  
  piVar2 = DAT_08001a10;
  cVar1 = *(char *)(*DAT_08001a10 + 8);
  if ((cVar1 != '\x02') && (cVar1 != '\x04')) {
    if ((cVar1 == '\x03') || (cVar1 == '\x05')) {
      FUN_08000c10();
      uVar3 = *(undefined *)(*piVar2 + 8);
      goto LAB_08001a02;
    }
    if (cVar1 == '\a') {
      (**(code **)(*DAT_08001a14 + 0xc))();
    }
  }
  uVar3 = 8;
LAB_08001a02:
  *(undefined *)(*piVar2 + 8) = uVar3;
  FUN_08001ea8(0,*(undefined *)(DAT_08001a70 + 0x2c),param_3,param_4,unaff_r4,in_lr);
  if (*(char *)(*DAT_08001a74 + 8) == '\b') {
    *DAT_08001a78 = 0x1000;
    *DAT_08001a7c = 0x10;
  }
  else if (*(char *)(*DAT_08001a74 + 8) == '\t') {
    return 1;
  }
  return 0;
}

