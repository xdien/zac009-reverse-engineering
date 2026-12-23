
void FUN_080058c4(uint param_1,int param_2)

{
  char cVar1;
  int iVar2;
  int iVar3;
  uint uVar4;
  int iVar5;
  
  iVar2 = DAT_08005968;
  iVar3 = DAT_08005964;
  uVar4 = 0;
  if ((*(char *)(DAT_08005964 + 0x12) == '\x03') || (*(char *)(DAT_08005964 + 0x12) == '\x04')) {
    do {
      *(undefined *)(iVar2 + uVar4) = 0;
      uVar4 = uVar4 + 1 & 0xff;
    } while (uVar4 < 0x20);
    uVar4 = 0;
    cVar1 = *(char *)(iVar3 + 1);
    iVar5 = DAT_08005964 + 0x2a;
    iVar3 = DAT_08005964 + 0x2e;
    do {
      if (cVar1 == '\x01') {
        *(undefined *)(iVar2 + uVar4) = *(undefined *)(iVar5 + uVar4);
      }
      else {
        *(undefined *)(iVar2 + uVar4) = *(undefined *)(iVar3 + uVar4);
      }
      uVar4 = uVar4 + 1 & 0xff;
    } while (uVar4 < 4);
    *(undefined *)(iVar2 + 4) = 0x32;
    *(undefined *)(iVar2 + 5) = 0x30;
    uVar4 = 0;
    iVar3 = DAT_08005964 + 0x1a;
    do {
      *(undefined *)(iVar2 + uVar4 + 6) = *(undefined *)(iVar3 + uVar4);
      uVar4 = uVar4 + 1 & 0xff;
    } while (uVar4 < 2);
    for (uVar4 = 0; uVar4 < param_1; uVar4 = uVar4 + 1 & 0xff) {
      *(undefined *)(iVar2 + uVar4 + 8) = *(undefined *)(param_2 + uVar4);
    }
    for (uVar4 = 0; uVar4 < 0x1c; uVar4 = uVar4 + 1 & 0xff) {
      FUN_08009a90(*(undefined *)(iVar2 + uVar4));
    }
  }
  else {
    FUN_08005124(DAT_08005968,param_2,0x14);
    do {
      FUN_08009a90(*(undefined *)(iVar2 + uVar4));
      uVar4 = uVar4 + 1 & 0xff;
    } while (uVar4 < 0x14);
  }
  return;
}

