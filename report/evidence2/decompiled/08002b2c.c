
void boot_vector_53(void)

{
  undefined4 uVar1;
  undefined uVar2;
  int iVar3;
  
  uVar1 = DAT_08002b54;
  iVar3 = FUN_08002c0a(DAT_08002b54,0x525);
  if (iVar3 != 0) {
    uVar2 = FUN_08002d24(uVar1);
    FUN_08001c7c(uVar2,1);
    return;
  }
  return;
}

