
undefined4 FUN_080093a8(void)

{
  *(byte *)(*DAT_080093c4 + 9) = *(byte *)(*DAT_080093c4 + 9) | 0x20;
  (**(code **)(*DAT_080093c8 + 0x1c))();
  return 0;
}

