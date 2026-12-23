
undefined4 FUN_08009370(void)

{
  int iVar1;
  
  iVar1 = *DAT_0800939c;
  if (((*(byte *)(iVar1 + 3) <= *(byte *)(DAT_080093a0 + 1)) && (*(char *)(iVar1 + 2) == '\0')) &&
     (*(short *)(iVar1 + 4) == 0)) {
    *(byte *)(iVar1 + 10) = *(byte *)(iVar1 + 3);
    (**(code **)(*DAT_080093a4 + 4))();
    return 0;
  }
  return 2;
}

