
undefined4 FUN_08007b54(void)

{
  char cVar1;
  int *piVar2;
  undefined uVar3;
  
  piVar2 = DAT_08007b98;
  cVar1 = *(char *)(*DAT_08007b98 + 8);
  if ((cVar1 == '\x02') || (cVar1 == '\x04')) {
    uVar3 = 8;
  }
  else if ((cVar1 == '\x03') || (cVar1 == '\x05')) {
    FUN_08005ef4();
    uVar3 = *(undefined *)(*piVar2 + 8);
  }
  else if (cVar1 == '\a') {
    (**(code **)(*DAT_08007b9c + 0xc))();
    uVar3 = 8;
  }
  else {
    uVar3 = 8;
  }
  *(undefined *)(*piVar2 + 8) = uVar3;
  FUN_08008ac8(0,*(undefined *)(DAT_08007bf8 + 0x2c));
  cVar1 = *(char *)(*DAT_08007bfc + 8);
  if (cVar1 == '\b') {
    *DAT_08007c00 = 0x1000;
    *DAT_08007c04 = 0x10;
  }
  if (cVar1 != '\t') {
    return 0;
  }
  return 1;
}

