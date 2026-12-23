
void boot_vector_54(void)

{
  char cVar1;
  undefined4 uVar2;
  char *pcVar3;
  char cVar4;
  int iVar5;
  uint uVar6;
  
  uVar2 = DAT_08002bd4;
  iVar5 = FUN_08002c0a(DAT_08002bd4,0x525);
  if (iVar5 != 0) {
    cVar4 = FUN_08002d24(uVar2);
    if (*DAT_08002bd8 == '\x01') {
      *DAT_08002bdc = cVar4;
    }
    pcVar3 = DAT_08002be0;
    if (*DAT_08002be0 == '\x01') {
      DAT_08002be0[1] = '\0';
      iVar5 = DAT_08002be4;
      uVar6 = (byte)pcVar3[2] + 1;
      *(char *)(DAT_08002be4 + (uint)(byte)pcVar3[2] + 8) = cVar4;
      pcVar3[2] = (char)uVar6;
      if ((uVar6 & 0xff) < 0xe) {
        return;
      }
      *(undefined *)(iVar5 + 0x20) = *(undefined *)(iVar5 + 0x14);
      cVar1 = *(char *)(iVar5 + 0x15);
      *(char *)(iVar5 + 0x21) = cVar1;
      *pcVar3 = '\0';
      pcVar3[2] = '\0';
      if (cVar1 == 'Z') {
        pcVar3[3] = '\x01';
        pcVar3[4] = '\x01';
      }
    }
    else if (*DAT_08002be0 != '\0') {
      return;
    }
    if (cVar4 == '\x7f') {
      cVar4 = pcVar3[1];
      pcVar3[1] = cVar4 + '\x01';
      if ((char)(cVar4 + '\x01') == '\x03') {
        *pcVar3 = '\x01';
        pcVar3[2] = '\0';
        return;
      }
    }
    else {
      pcVar3[1] = '\0';
    }
  }
  return;
}

