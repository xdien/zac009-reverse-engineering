
void boot_vector_53(void)

{
  undefined *puVar1;
  undefined4 uVar2;
  char cVar3;
  uint uVar4;
  int iVar5;
  char *pcVar6;
  uint uVar7;
  
  uVar2 = DAT_08002b54;
  iVar5 = FUN_08002c0a(DAT_08002b54,0x525);
  if (iVar5 == 0) {
    return;
  }
  cVar3 = FUN_08002d24(uVar2);
  puVar1 = DAT_08001d14;
  if ((DAT_08001d14[2] != '\x01') || (DAT_08001d14[7] == '\x01')) {
    pcVar6 = DAT_08001d14 + 0x10;
    *pcVar6 = DAT_08001d14[0x11];
    puVar1[0x11] = cVar3;
    if ((*pcVar6 == 'C') && (puVar1[0x11] == '\x11')) {
      *DAT_08001d18 = 1;
    }
    if (puVar1[1] == '\0') {
      if (cVar3 == 'w') {
        *(short *)(puVar1 + 8) = *(short *)(DAT_08001d14 + 8) + 1;
      }
      else if ((cVar3 == -0x12) && (*(short *)(DAT_08001d14 + 8) == 3)) {
        puVar1[1] = 1;
      }
      else {
        *(undefined2 *)(puVar1 + 8) = 0;
      }
      *(undefined2 *)(puVar1 + 10) = 0;
      return;
    }
    if (puVar1[1] == '\x01') {
      *(undefined2 *)(puVar1 + 8) = 0;
      iVar5 = DAT_08001d1c;
      uVar7 = *(ushort *)(puVar1 + 10) + 1;
      *(char *)(DAT_08001d1c + (uint)*(ushort *)(puVar1 + 10) + 4) = cVar3;
      *(short *)(puVar1 + 10) = (short)uVar7;
      uVar4 = (uint)*(ushort *)(iVar5 + 0xc);
      if (uVar4 + 0xc <= (uVar7 & 0xffff)) {
        *(undefined *)(iVar5 + 0xd6) = *(undefined *)(uVar4 + iVar5 + 0xe);
        cVar3 = *(char *)(uVar4 + DAT_08001d1c + 0xf);
        *(char *)(iVar5 + 0xd7) = cVar3;
        puVar1[1] = 0;
        *(undefined2 *)(puVar1 + 10) = 0;
        if (cVar3 == -0x56) {
          *puVar1 = 1;
          puVar1[2] = 1;
          *(undefined2 *)(puVar1 + 0xc) = 0;
          puVar1[7] = 1;
        }
      }
    }
  }
  return;
}

