
void FUN_080097a4(undefined4 param_1,undefined4 param_2,undefined4 param_3,undefined4 param_4)

{
  int iVar1;
  int iVar2;
  
  if (*(char *)(DAT_08009824 + 4) == '\x01') {
    *(undefined *)(DAT_08009824 + 4) = 0;
    iVar2 = FUN_08005b2c();
    iVar1 = DAT_08009828;
    if ((iVar2 == 0) || (*(char *)(DAT_08009828 + -1) != -0x56)) {
      *(undefined *)(DAT_08009828 + 3) = 0xee;
      *(undefined *)(iVar1 + 4) = 0x52;
      *(undefined2 *)(iVar1 + 0xc) = 0;
      FUN_0800982c(0x52,0xee,param_3,param_4);
      return;
    }
    *(undefined *)(DAT_08009828 + 3) = 0xee;
    *(undefined *)(iVar1 + 5) = *(undefined *)(iVar1 + -0x19b);
    *(undefined *)(iVar1 + 6) = *(undefined *)(iVar1 + -0x19a);
    *(undefined *)(iVar1 + 7) = *(undefined *)(iVar1 + -0x199);
    *(undefined *)(iVar1 + 8) = *(undefined *)(iVar1 + -0x198);
    *(undefined *)(iVar1 + 9) = *(undefined *)(iVar1 + -0x197);
    *(undefined *)(iVar1 + 10) = *(undefined *)(iVar1 + -0x196);
    *(undefined *)(iVar1 + 0xb) = *(undefined *)(iVar1 + -0x195);
    *(undefined *)(iVar1 + 0x19f) = 0xaa;
    if (*(char *)(iVar1 + -0x19c) == -0x5f) {
      FUN_0800a1a0();
    }
    else if (*(char *)(iVar1 + -0x19c) == -0x5e) {
      FUN_0800802c();
    }
  }
  return;
}

