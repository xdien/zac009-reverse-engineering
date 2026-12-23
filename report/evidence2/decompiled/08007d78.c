
void FUN_08007d78(int param_1,uint param_2)

{
  char *pcVar1;
  byte bVar2;
  ushort uVar3;
  int iVar4;
  int iVar5;
  uint uVar6;
  uint uVar7;
  
  iVar4 = DAT_08007e68;
  pcVar1 = (char *)(DAT_08007e68 + 8);
  if ((*pcVar1 == '\x01') && (*(byte *)(DAT_08007e68 + 0x12) != param_2)) {
    return;
  }
  *(char *)(DAT_08007e68 + 0x12) = (char)param_2;
  if (*(char *)(iVar4 + 5) == '\0' && *(char *)(iVar4 + 6) == '\0') {
    if (param_1 == 0x77) {
      *(short *)(iVar4 + 0x1c) = *(short *)(DAT_08007e68 + 0x1c) + 1;
      *(undefined *)(iVar4 + 7) = 0;
    }
    else if (param_1 == 0x55) {
      *(char *)(iVar4 + 7) = *(char *)(DAT_08007e68 + 7) + '\x01';
      *(undefined2 *)(iVar4 + 0x1c) = 0;
    }
    else if ((param_1 == 0xee) && (*(short *)(DAT_08007e68 + 0x1c) == 3)) {
      *(undefined *)(iVar4 + 5) = 1;
      *(undefined *)(iVar4 + 6) = 0;
    }
    else if ((param_1 == 0xdd) && (*(char *)(DAT_08007e68 + 7) == '\x03')) {
      if (*pcVar1 == '\x01') {
        return;
      }
      *(undefined *)(iVar4 + 6) = 1;
      *(undefined *)(iVar4 + 5) = 0;
    }
    else {
      *(undefined2 *)(iVar4 + 0x1c) = 0;
      *(undefined *)(iVar4 + 7) = 0;
    }
    *(undefined2 *)(iVar4 + 0x1e) = 0;
    *(undefined *)(iVar4 + 0x10) = 0;
  }
  else {
    if (*(char *)(iVar4 + 5) != '\x01') {
      if (*(char *)(iVar4 + 6) != '\x01') {
        return;
      }
      *(undefined2 *)(iVar4 + 0x1c) = 0;
      *(undefined *)(iVar4 + 7) = 0;
      bVar2 = *(byte *)(iVar4 + 0x10);
      *(char *)(DAT_08007e6c + (uint)bVar2) = (char)param_1;
      uVar6 = bVar2 + 1;
      *(char *)(iVar4 + 0x10) = (char)uVar6;
      if ((uVar6 & 0xff) < 7) {
        return;
      }
      *(undefined *)(iVar4 + 6) = 0;
      *(undefined *)(iVar4 + 0x10) = 0;
      if (param_1 != 0xa5) {
        return;
      }
      *(undefined *)(iVar4 + 0x11) = 1;
      *(undefined *)(iVar4 + 9) = 1;
      *(undefined2 *)(iVar4 + 0x22) = 0;
      return;
    }
    *(undefined2 *)(iVar4 + 0x1c) = 0;
    *(undefined *)(iVar4 + 0x10) = 0;
    *(undefined *)(iVar4 + 7) = 0;
    iVar5 = DAT_08007e70;
    uVar3 = *(ushort *)(iVar4 + 0x1e);
    *(char *)(DAT_08007e70 + (uint)uVar3 + 4) = (char)param_1;
    uVar7 = uVar3 + 1;
    *(short *)(iVar4 + 0x1e) = (short)uVar7;
    uVar6 = (uint)*(ushort *)(iVar5 + 0xc);
    if (uVar6 + 0xc <= (uVar7 & 0xffff)) {
      *(undefined *)(iVar5 + 0x19e) = *(undefined *)(uVar6 + iVar5 + 0xe);
      *(undefined *)(iVar5 + 0x19f) = *(undefined *)(uVar6 + iVar5 + 0xf);
      *(undefined *)(iVar4 + 5) = 0;
      *(undefined2 *)(iVar4 + 0x1e) = 0;
      if (*(char *)(iVar5 + 5) == *DAT_08007e74) {
        *(undefined *)(iVar4 + 4) = 1;
        if (param_2 != 2) {
          *(undefined *)(iVar4 + 8) = 1;
          *(undefined2 *)(iVar4 + 0x20) = 0;
          return;
        }
        *(undefined *)(iVar4 + 9) = 1;
        *(undefined2 *)(iVar4 + 0x22) = 0;
        return;
      }
    }
  }
  return;
}

