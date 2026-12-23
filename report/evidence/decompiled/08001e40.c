
void FUN_08001e40(uint param_1)

{
  byte bVar1;
  int iVar2;
  uint uVar3;
  int iVar4;
  
  iVar2 = DAT_08001e80;
  bVar1 = *DAT_08001e7c;
  for (uVar3 = 0; uVar3 < bVar1; uVar3 = uVar3 + 1) {
    iVar4 = iVar2 + (uVar3 & 0xff) * 4;
    *(uint *)(iVar4 + 0xc00) = *(uint *)(iVar4 + 0xc00) & 0x8f8f | uVar3 & 0xff | 0x8080;
  }
  *DAT_08001e84 = param_1 | 0x80;
  return;
}

