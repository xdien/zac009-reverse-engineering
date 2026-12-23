
void FUN_08000e88(void)

{
  int iVar1;
  uint uVar2;
  
  FUN_08001a18(DAT_08000eb4,0x98,0x40);
  FUN_08001ee8(1,0x3000);
  iVar1 = DAT_08000eb4;
  uVar2 = 0;
  do {
    FUN_08001c7c(*(undefined *)(iVar1 + uVar2),0);
    uVar2 = uVar2 + 1 & 0xff;
  } while (uVar2 < 0x40);
  return;
}

