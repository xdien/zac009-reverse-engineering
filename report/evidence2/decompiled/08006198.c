
void FUN_08006198(void)

{
  int iVar1;
  uint uVar2;
  
  FUN_08007ba0(DAT_080061c4,0x98,0x40);
  FUN_08008b0c(1,0x3000);
  iVar1 = DAT_080061c4;
  uVar2 = 0;
  do {
    FUN_08007d78(*(undefined *)(iVar1 + uVar2),0);
    uVar2 = uVar2 + 1 & 0xff;
  } while (uVar2 < 0x40);
  return;
}

