
void FUN_080094cc(void)

{
  undefined *puVar1;
  uint uVar2;
  
  puVar1 = DAT_08009504;
  DAT_e000e010 = DAT_e000e010 & 0xfffffffd;
  uVar2 = *DAT_080094fc / DAT_08009500;
  *DAT_08009504 = (char)uVar2;
  *(ushort *)(puVar1 + 2) = ((ushort)uVar2 & 0xff) * 1000;
  return;
}

