
char FUN_08007c58(void)

{
  undefined4 uVar1;
  int iVar2;
  char cVar3;
  
  uVar1 = DAT_08007c84;
  cVar3 = '\0';
  do {
    iVar2 = FUN_08006696(uVar1,2);
    if (iVar2 == 0) {
      return cVar3;
    }
    cVar3 = cVar3 + '\x01';
    FUN_0800c1c4(0x14);
  } while (cVar3 != -6);
  return -6;
}

