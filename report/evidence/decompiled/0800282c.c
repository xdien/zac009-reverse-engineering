
void FUN_0800282c(void)

{
  undefined *puVar1;
  ushort uVar2;
  uint uVar3;
  int iVar4;
  byte bVar5;
  undefined *puVar6;
  
  puVar6 = DAT_080028b4;
  *DAT_080028b4 = 0x77;
  puVar6[1] = 0x77;
  puVar6[2] = 0x77;
  puVar6[3] = 0xee;
  puVar1 = DAT_080028b4;
  bVar5 = puVar6[0xd] ^
          puVar6[0xc] ^
          puVar6[0xb] ^
          puVar6[10] ^ puVar6[9] ^ puVar6[8] ^ puVar6[7] ^ puVar6[6] ^ puVar6[5] ^ puVar6[4];
  for (uVar3 = 0; uVar3 < *(ushort *)(puVar6 + 0xc); uVar3 = uVar3 + 1 & 0xffff) {
    bVar5 = bVar5 ^ puVar6[uVar3 + 0xe];
  }
  DAT_080028b4[*(ushort *)(puVar6 + 0xc) + 0xe] = bVar5;
  puVar1[*(ushort *)(puVar6 + 0xc) + 0xf] = 0xaa;
  puVar1 = DAT_080028b4;
  if (*(char *)(DAT_080028b8 + 7) == '\0') {
    uVar2 = *(short *)(puVar6 + 0xc) + 0x10;
    uVar3 = 0;
    if (uVar2 != 0) {
      puVar6 = DAT_080028b4;
      if (uVar2 >> 6 != 0) {
        for (; uVar3 < uVar2 >> 6; uVar3 = uVar3 + 1 & 0xffff) {
          FUN_08002f2c(puVar1 + uVar3 * 0x40,0x118,0x40);
          FUN_08001fa8(2);
          do {
            iVar4 = FUN_08001374(2);
          } while (iVar4 == 0x30);
        }
        puVar6 = puVar1 + uVar3 * 0x40;
      }
      iVar4 = DAT_08002f24;
      if ((uVar2 & 0x3f) != 0) {
        uVar3 = 0;
        do {
          if (uVar3 < (uVar2 & 0x3f)) {
            *(undefined *)(iVar4 + uVar3) = puVar6[uVar3];
          }
          else {
            *(undefined *)(iVar4 + uVar3) = 0;
          }
          uVar3 = uVar3 + 1 & 0xffff;
        } while (uVar3 < 0x40);
        FUN_08002f2c(DAT_08002f24,0x118,0x40);
        FUN_08001fa8(2);
        do {
          iVar4 = FUN_08001374(2);
        } while (iVar4 == 0x30);
      }
    }
    return;
  }
  for (uVar3 = 0; uVar3 < *(ushort *)(puVar6 + 0xc) + 0x10; uVar3 = uVar3 + 1 & 0xffff) {
    FUN_080029f8(puVar6[uVar3]);
  }
  return;
}

