
void app_vector_54(void)

{
  byte bVar1;
  char cVar2;
  undefined4 uVar3;
  char *pcVar4;
  char cVar5;
  int iVar6;
  uint uVar7;
  
  uVar3 = DAT_08009cc8;
  iVar6 = FUN_08009d2a(DAT_08009cc8,0x525);
  if (iVar6 != 0) {
    cVar5 = FUN_08009e5c(uVar3);
    pcVar4 = DAT_08009ccc;
    if (*DAT_08009ccc == '\x01') {
      DAT_08009ccc[1] = '\0';
      iVar6 = DAT_08009cd0;
      bVar1 = pcVar4[2];
      *(char *)(DAT_08009cd0 + (uint)bVar1 + 8) = cVar5;
      uVar7 = bVar1 + 1;
      pcVar4[2] = (char)uVar7;
      if (0x10 < (uVar7 & 0xff)) {
        *(undefined *)(iVar6 + 0x20) = *(undefined *)(iVar6 + 0x16);
        bVar1 = *(byte *)(iVar6 + 0x17);
        *(byte *)(iVar6 + 0x21) = bVar1;
        cVar2 = *(char *)(iVar6 + 0x18);
        *(char *)(iVar6 + 0x22) = cVar2;
        if (bVar1 != pcVar4[6]) {
          pcVar4[6] = bVar1;
          pcVar4[8] = '\0';
          pcVar4[9] = '\0';
          if ((bVar1 & 0x30) == 0) {
            *(byte *)(DAT_08009cd4 + 2) = *(byte *)(DAT_08009cd4 + 2) & 0xfd;
          }
          else {
            *(byte *)(DAT_08009cd4 + 2) = *(byte *)(DAT_08009cd4 + 2) | 2;
          }
        }
        *pcVar4 = '\0';
        pcVar4[2] = '\0';
        if (cVar2 == 'Z') {
          pcVar4[3] = '\x01';
          pcVar4[4] = '\x01';
        }
      }
    }
    if (*pcVar4 == '\0') {
      if (cVar5 == '\x7f') {
        pcVar4[1] = pcVar4[1] + '\x01';
      }
      else {
        pcVar4[1] = '\0';
      }
      if (pcVar4[1] == '\x03') {
        *pcVar4 = '\x01';
        pcVar4[2] = '\0';
      }
    }
  }
  return;
}

