
undefined4 FUN_080024bc(void)

{
  *(byte *)(*DAT_080024d8 + 9) = *(byte *)(*DAT_080024d8 + 9) | 0x20;
  (**(code **)(*DAT_080024dc + 0x1c))();
  return 0;
}

