
void FUN_08000eb8(void)

{
  int iVar1;
  uint uVar2;
  
  iVar1 = DAT_08000ecc;
  uVar2 = 0;
  do {
    *(undefined *)(iVar1 + uVar2) = 0;
    uVar2 = uVar2 + 1 & 0xff;
  } while (uVar2 < 0x40);
  return;
}

