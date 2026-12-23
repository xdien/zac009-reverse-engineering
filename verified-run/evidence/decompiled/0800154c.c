
undefined4 FUN_0800154c(undefined4 param_1,undefined4 param_2,undefined4 param_3,undefined4 param_4)

{
  byte bVar1;
  int *piVar2;
  undefined uVar3;
  byte *pbVar4;
  undefined4 unaff_r4;
  undefined4 in_lr;
  
  piVar2 = DAT_0800159c;
  pbVar4 = (byte *)*DAT_0800159c;
  bVar1 = pbVar4[8];
  if ((bVar1 == 2) || (bVar1 == 4)) {
    FUN_08000b5c();
    uVar3 = *(undefined *)(*piVar2 + 8);
  }
  else {
    if (bVar1 == 6) {
      if ((pbVar4[1] == 5) && ((*pbVar4 & 0x7f) == 0)) {
        FUN_08001e40(pbVar4[3]);
        (**(code **)(*DAT_080015a0 + 0x20))();
      }
      (**(code **)(*DAT_080015a4 + 8))();
    }
    uVar3 = 8;
  }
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

