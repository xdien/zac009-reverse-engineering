
void FUN_080027a4(undefined4 param_1,undefined4 param_2,undefined4 param_3,undefined4 param_4)

{
  int iVar1;
  int iVar2;
  
  if (*DAT_08002824 == '\x01') {
    *DAT_08002824 = '\0';
    iVar2 = FUN_08000848();
    iVar1 = DAT_08002828;
    if ((iVar2 == 0) || (*(char *)(DAT_08002828 + -1) != -0x56)) {
      *(undefined *)(DAT_08002828 + 3) = 0xee;
      *(undefined *)(iVar1 + 4) = 0x52;
      *(undefined2 *)(iVar1 + 0xc) = 0;
      FUN_0800282c(0x52,0xee,param_3,param_4);
      return;
    }
    *(undefined *)(DAT_08002828 + 3) = 0xee;
    *(undefined *)(iVar1 + 5) = *(undefined *)(iVar1 + -0xd3);
    *(undefined *)(iVar1 + 6) = *(undefined *)(iVar1 + -0xd2);
    *(undefined *)(iVar1 + 7) = *(undefined *)(iVar1 + -0xd1);
    *(undefined *)(iVar1 + 8) = *(undefined *)(iVar1 + -0xd0);
    *(undefined *)(iVar1 + 9) = *(undefined *)(iVar1 + -0xcf);
    *(undefined *)(iVar1 + 10) = *(undefined *)(iVar1 + -0xce);
    *(undefined *)(iVar1 + 0xb) = *(undefined *)(iVar1 + -0xcd);
    *(undefined *)(iVar1 + 0xd7) = 0xaa;
    if (*(char *)(iVar1 + -0xd4) == -0x5f) {
      FUN_08002f58();
    }
    else if (*(char *)(iVar1 + -0xd4) == -0x5e) {
      FUN_08001ba4();
    }
  }
  return;
}

