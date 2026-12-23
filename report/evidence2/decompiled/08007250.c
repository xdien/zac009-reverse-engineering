
void FUN_08007250(void)

{
  char cVar1;
  short sVar2;
  int iVar3;
  byte *pbVar4;
  byte bVar5;
  short sVar6;
  uint uVar7;
  uint uVar8;
  ushort uVar9;
  
  pbVar4 = DAT_0800733c;
  iVar3 = DAT_08007338;
  sVar2 = *(short *)(DAT_08007338 + 10);
  sVar6 = sVar2 + 1;
  uVar9 = sVar2 + 1;
  bVar5 = *DAT_0800733c;
  if (*DAT_08007334 == '\x03') {
    uVar7 = bVar5 & 0xbf;
    bVar5 = (byte)uVar7;
    *DAT_0800733c = bVar5;
    if (sVar2 == 0) {
      if ((int)(uVar7 << 0x18) < 0) {
        *pbVar4 = bVar5 & 0x7f;
      }
      else {
        *pbVar4 = bVar5 | 0x80;
      }
    }
    *(short *)(iVar3 + 10) = sVar6;
    if (100 < uVar9) {
      *(undefined2 *)(iVar3 + 10) = 0;
    }
  }
  else if (*DAT_08007334 == '\x01') {
    uVar7 = bVar5 & 0x7f;
    bVar5 = (byte)uVar7;
    *DAT_0800733c = bVar5;
    if (sVar2 == 0) {
      if ((int)(uVar7 << 0x19) < 0) {
        *pbVar4 = bVar5 & 0xbf;
      }
      else {
        *pbVar4 = bVar5 | 0x40;
      }
    }
    *(short *)(iVar3 + 10) = sVar6;
    if (100 < uVar9) {
      *(undefined2 *)(iVar3 + 10) = 0;
    }
  }
  else {
    if (sVar2 == 0) {
      if (bVar5 >> 6 == 0) {
        *DAT_0800733c = bVar5 | 0xc0;
      }
      else {
        *DAT_0800733c = bVar5 & 0x3f;
      }
    }
    *(short *)(iVar3 + 10) = sVar6;
    if (100 < uVar9) {
      *(undefined2 *)(iVar3 + 10) = 0;
    }
  }
  cVar1 = *DAT_08007344;
  if (*DAT_08007340 == '\x01') {
    bVar5 = cVar1 + *DAT_08007348;
    if (6 < bVar5) {
      bVar5 = bVar5 - 6;
    }
    sVar2 = *(short *)(iVar3 + 0xc);
    if (sVar2 == 0) {
      uVar8 = 1 << (uint)(byte)(bVar5 - 1);
      uVar7 = (uVar8 | 0xc0) & (uint)*pbVar4;
      bVar5 = (byte)uVar7;
      *pbVar4 = bVar5;
      if ((uVar8 & uVar7) == 0) {
        *pbVar4 = (byte)uVar8 | bVar5;
      }
      else {
        *pbVar4 = bVar5 & ~(byte)uVar8;
      }
    }
    *(short *)(iVar3 + 0xc) = sVar2 + 1;
    if (0x32 < (ushort)(sVar2 + 1U)) {
      *(undefined2 *)(iVar3 + 0xc) = 0;
      return;
    }
  }
  else {
    bVar5 = *pbVar4;
    *pbVar4 = bVar5 & 0xc0;
    if (cVar1 != '\0') {
      *pbVar4 = (byte)(1 << (uint)(byte)(cVar1 - 1)) | bVar5 & 0xc0;
    }
  }
  return;
}

