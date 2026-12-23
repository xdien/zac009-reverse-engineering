
void FUN_0800982c(void)

{
  char cVar1;
  short sVar2;
  int iVar3;
  undefined *puVar4;
  undefined4 uVar5;
  ushort uVar6;
  uint uVar7;
  uint uVar8;
  int iVar9;
  byte bVar10;
  uint uVar11;
  uint uVar12;
  undefined *puVar13;
  
  puVar13 = DAT_080098e4;
  *DAT_080098e4 = 0x77;
  puVar13[1] = 0x77;
  puVar13[2] = 0x77;
  puVar13[3] = 0xee;
  puVar4 = DAT_080098e4;
  bVar10 = puVar13[0xd] ^
           puVar13[0xc] ^
           puVar13[0xb] ^
           puVar13[10] ^ puVar13[9] ^ puVar13[8] ^ puVar13[7] ^ puVar13[6] ^ puVar13[5] ^ puVar13[4]
  ;
  for (uVar8 = 0; uVar8 < *(ushort *)(puVar13 + 0xc); uVar8 = uVar8 + 1 & 0xffff) {
    bVar10 = bVar10 ^ puVar13[uVar8 + 0xe];
  }
  DAT_080098e4[*(ushort *)(puVar13 + 0xc) + 0xe] = bVar10;
  puVar4[*(ushort *)(puVar13 + 0xc) + 0xf] = 0xaa;
  uVar8 = DAT_0800a0b8;
  uVar5 = DAT_0800a0b4;
  puVar4 = DAT_080098e4;
  iVar3 = DAT_080058bc;
  iVar9 = DAT_080057ec;
  cVar1 = *(char *)(DAT_080098e8 + 0x12);
  if (cVar1 == '\0') {
    uVar6 = *(short *)(puVar13 + 0xc) + 0x10;
    uVar12 = 0;
    if (uVar6 != 0) {
      puVar13 = DAT_080098e4;
      if (uVar6 >> 6 != 0) {
        for (; uVar12 < uVar6 >> 6; uVar12 = uVar12 + 1 & 0xffff) {
          FUN_0800a174(puVar4 + uVar12 * 0x40,0x118,0x40);
          FUN_08008bd0(2);
          uVar7 = 0;
          while (iVar9 = FUN_080066e8(2), iVar9 == 0x30) {
            uVar7 = uVar7 + 1;
            if (uVar8 <= uVar7) {
              FUN_080066a4(uVar5,0x100);
              FUN_0800614e(100);
              FUN_080066a8(uVar5,0x100);
              return;
            }
          }
        }
        puVar13 = puVar4 + uVar12 * 0x40;
      }
      iVar9 = DAT_0800a0bc;
      if ((uVar6 & 0x3f) != 0) {
        uVar12 = 0;
        do {
          if (uVar12 < (uVar6 & 0x3f)) {
            *(undefined *)(iVar9 + uVar12) = puVar13[uVar12];
          }
          else {
            *(undefined *)(iVar9 + uVar12) = 0;
          }
          uVar12 = uVar12 + 1 & 0xffff;
        } while (uVar12 < 0x40);
        FUN_0800a174(DAT_0800a0bc,0x118,0x40);
        FUN_08008bd0(2);
        uVar12 = 0;
        while (iVar9 = FUN_080066e8(2), iVar9 == 0x30) {
          uVar12 = uVar12 + 1;
          if (uVar8 <= uVar12) {
            FUN_080066a4(uVar5,0x100);
            FUN_0800614e(100);
            FUN_080066a8(uVar5,0x100);
            return;
          }
        }
      }
    }
    return;
  }
  if (((cVar1 != '\x03') && (cVar1 != '\x04')) && (cVar1 != '\x05')) {
    if (cVar1 != '\x06') {
      for (uVar8 = 0; uVar8 < *(ushort *)(puVar13 + 0xc) + 0x10; uVar8 = uVar8 + 1 & 0xffff) {
        FUN_08009a04(puVar13[uVar8]);
      }
      return;
    }
    uVar12 = (uint)(ushort)(*(short *)(puVar13 + 0xc) + 0x10);
    uVar8 = 0;
    do {
      *(undefined *)(iVar9 + uVar8) = 0;
      uVar8 = uVar8 + 1 & 0xffff;
    } while (uVar8 < 0x30);
    if (uVar12 / 0x30 != 0) {
      for (uVar8 = 0; uVar8 < uVar12 / 0x30; uVar8 = uVar8 + 1 & 0xffff) {
        uVar7 = 0;
        do {
          *(undefined *)(iVar9 + uVar7) = puVar4[uVar7 + uVar8 * 0x30];
          uVar7 = uVar7 + 1 & 0xffff;
        } while (uVar7 < 0x30);
        uVar7 = 0;
        do {
          FUN_08009a90(*(undefined *)(iVar9 + uVar7));
          uVar7 = uVar7 + 1 & 0xffff;
        } while (uVar7 < 0x30);
        FUN_0800614e(0x6e);
      }
    }
    uVar8 = uVar12 % 0x30;
    if (uVar8 == 0) {
      return;
    }
    for (uVar7 = 0; uVar7 < uVar8; uVar7 = uVar7 + 1 & 0xffff) {
      *(undefined *)(iVar9 + uVar7) = puVar4[uVar7 + (uVar12 - uVar8)];
    }
    for (uVar12 = 0; uVar12 < uVar8; uVar12 = uVar12 + 1 & 0xffff) {
      FUN_08009a90(*(undefined *)(iVar9 + uVar12));
    }
    FUN_0800614e(0x6e);
    return;
  }
  sVar2 = *(short *)(puVar13 + 0xc);
  uVar8 = 0;
  do {
    *(undefined *)(iVar3 + uVar8) = 0;
    iVar9 = DAT_080058c0;
    uVar8 = uVar8 + 1 & 0xffff;
  } while (uVar8 < 0x14);
  uVar8 = (ushort)(sVar2 + 0x10) / 0x14;
  if (uVar8 != 0) {
    for (uVar12 = 0; uVar12 < uVar8; uVar12 = uVar12 + 1 & 0xffff) {
      uVar7 = 0;
      do {
        *(undefined *)(iVar3 + uVar7) = puVar4[uVar7 + uVar12 * 0x14];
        uVar7 = uVar7 + 1 & 0xffff;
      } while (uVar7 < 0x14);
      FUN_080058c4(0x14,DAT_080058bc);
      if (*(char *)(iVar9 + 0x12) == '\x03') {
        FUN_0800614e(0x1e);
      }
      if (*(char *)(iVar9 + 0x12) == '\x05') {
        FUN_0800614e(0x1e);
      }
    }
  }
  uVar12 = (uint)(ushort)(sVar2 + 0x10) % 0x14;
  if (uVar12 != 0) {
    for (uVar7 = 0; uVar11 = uVar12, uVar7 < uVar12; uVar7 = uVar7 + 1 & 0xffff) {
      *(undefined *)(iVar3 + uVar7) = puVar4[uVar7 + uVar8 * 0x14];
    }
    for (; uVar11 < 0x14; uVar11 = uVar11 + 1 & 0xffff) {
      *(undefined *)(iVar3 + uVar11) = 0;
    }
    FUN_080058c4(uVar12,DAT_080058bc);
    if (*(char *)(iVar9 + 0x12) == '\x03') {
      FUN_0800614e(0x1e);
    }
    if (*(char *)(iVar9 + 0x12) == '\x05') {
      FUN_0800614e(0x1e);
      return;
    }
  }
  return;
}

