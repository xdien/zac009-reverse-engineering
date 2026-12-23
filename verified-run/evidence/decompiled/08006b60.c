
undefined4 FUN_08006b60(void)

{
  byte bVar1;
  char cVar2;
  int *piVar3;
  undefined uVar4;
  byte *pbVar5;
  
  piVar3 = DAT_08006bb4;
  pbVar5 = (byte *)*DAT_08006bb4;
  bVar1 = pbVar5[8];
  if ((bVar1 == 2) || (bVar1 == 4)) {
    FUN_08005e3c();
    uVar4 = *(undefined *)(*piVar3 + 8);
  }
  else if (bVar1 == 6) {
    if ((pbVar5[1] == 5) && ((*pbVar5 & 0x7f) == 0)) {
      FUN_08008a60(pbVar5[3]);
      (**(code **)(*DAT_08006bb8 + 0x20))();
    }
    (**(code **)(*DAT_08006bbc + 8))();
    uVar4 = 8;
  }
  else {
    uVar4 = 8;
  }
  *(undefined *)(*piVar3 + 8) = uVar4;
  FUN_08008ac8(0,*(undefined *)(DAT_08007bf8 + 0x2c));
  cVar2 = *(char *)(*DAT_08007bfc + 8);
  if (cVar2 == '\b') {
    *DAT_08007c00 = 0x1000;
    *DAT_08007c04 = 0x10;
  }
  if (cVar2 != '\t') {
    return 0;
  }
  return 1;
}

