
void FUN_08001c7c(int param_1,uint param_2)

{
  char cVar1;
  undefined *puVar2;
  int iVar3;
  uint uVar4;
  char *pcVar5;
  uint uVar6;
  
  puVar2 = DAT_08001d14;
  if ((DAT_08001d14[2] != '\x01') || ((byte)DAT_08001d14[7] == param_2)) {
    pcVar5 = DAT_08001d14 + 0x10;
    *pcVar5 = DAT_08001d14[0x11];
    puVar2[0x11] = (char)param_1;
    if ((*pcVar5 == 'C') && (puVar2[0x11] == '\x11')) {
      *DAT_08001d18 = 1;
    }
    if (puVar2[1] == '\0') {
      if (param_1 == 0x77) {
        *(short *)(puVar2 + 8) = *(short *)(DAT_08001d14 + 8) + 1;
      }
      else if ((param_1 == 0xee) && (*(short *)(DAT_08001d14 + 8) == 3)) {
        puVar2[1] = 1;
      }
      else {
        *(undefined2 *)(puVar2 + 8) = 0;
      }
      *(undefined2 *)(puVar2 + 10) = 0;
      return;
    }
    if (puVar2[1] == '\x01') {
      *(undefined2 *)(puVar2 + 8) = 0;
      iVar3 = DAT_08001d1c;
      uVar6 = *(ushort *)(puVar2 + 10) + 1;
      *(char *)(DAT_08001d1c + (uint)*(ushort *)(puVar2 + 10) + 4) = (char)param_1;
      *(short *)(puVar2 + 10) = (short)uVar6;
      uVar4 = (uint)*(ushort *)(iVar3 + 0xc);
      if (uVar4 + 0xc <= (uVar6 & 0xffff)) {
        *(undefined *)(iVar3 + 0xd6) = *(undefined *)(uVar4 + iVar3 + 0xe);
        cVar1 = *(char *)(uVar4 + DAT_08001d1c + 0xf);
        *(char *)(iVar3 + 0xd7) = cVar1;
        puVar2[1] = 0;
        *(undefined2 *)(puVar2 + 10) = 0;
        if (cVar1 == -0x56) {
          *puVar2 = 1;
          puVar2[2] = 1;
          *(undefined2 *)(puVar2 + 0xc) = 0;
          puVar2[7] = (char)param_2;
        }
      }
    }
  }
  return;
}

