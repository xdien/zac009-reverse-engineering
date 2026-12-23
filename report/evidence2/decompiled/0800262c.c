
void boot_vector_44(void)

{
  byte bVar1;
  byte *pbVar2;
  int iVar3;
  
  iVar3 = FUN_0800267e(0x40000000);
  pbVar2 = DAT_08002660;
  if (iVar3 != 0) {
    bVar1 = *DAT_08002660;
    *DAT_08002660 = bVar1 + 1;
    if (4 < (byte)(bVar1 + 1)) {
      *pbVar2 = 0;
      pbVar2[1] = 1;
    }
    FUN_08002664(0x40000000,2);
    return;
  }
  return;
}

