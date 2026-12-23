
undefined4 FUN_08002484(void)

{
  int iVar1;
  
  iVar1 = *DAT_080024b0;
  if (((*(byte *)(iVar1 + 3) <= *(byte *)(DAT_080024b4 + 1)) && (*(char *)(iVar1 + 2) == '\0')) &&
     (*(short *)(iVar1 + 4) == 0)) {
    *(byte *)(iVar1 + 10) = *(byte *)(iVar1 + 3);
    (**(code **)(*DAT_080024b8 + 4))();
    return 0;
  }
  return 2;
}

