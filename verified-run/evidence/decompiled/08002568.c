
undefined4 FUN_08002568(void)

{
  int *piVar1;
  int iVar2;
  int iVar3;
  
  piVar1 = DAT_080025a4;
  iVar2 = (**(code **)(*DAT_080025a8 + 0x18))
                    (*(undefined *)(*DAT_080025a4 + 5),*(undefined *)(*DAT_080025a4 + 3));
  iVar3 = *piVar1;
  if ((((*(char *)(iVar3 + 10) != '\0') && (iVar2 == 0)) && (*(char *)(iVar3 + 4) == '\0')) &&
     (*(char *)(iVar3 + 2) == '\0')) {
    (**(code **)(*DAT_080025ac + 0xc))();
    iVar2 = *piVar1;
    *(undefined *)(iVar2 + 0xb) = *(undefined *)(iVar2 + 5);
    *(undefined *)(iVar2 + 0xc) = *(undefined *)(iVar2 + 3);
    return 0;
  }
  return 2;
}

