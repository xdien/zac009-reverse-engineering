
void FUN_080061c8(void)

{
  int iVar1;
  uint uVar2;
  
  iVar1 = DAT_080061dc;
  uVar2 = 0;
  do {
    *(undefined *)(iVar1 + uVar2) = 0;
    uVar2 = uVar2 + 1 & 0xff;
  } while (uVar2 < 0x40);
  return;
}

