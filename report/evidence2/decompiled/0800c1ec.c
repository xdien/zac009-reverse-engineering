
void FUN_0800c1ec(void)

{
  char cVar1;
  char *pcVar2;
  int iVar3;
  char *pcVar4;
  char *pcVar5;
  ushort *puVar6;
  char *pcVar7;
  char *pcVar8;
  byte bVar9;
  ushort uVar10;
  int iVar11;
  uint uVar12;
  
  FUN_08007a44(0x8000000,0x5000);
  enableIRQinterrupts();
  FUN_08006700();
  FUN_08008cc4();
  iVar3 = DAT_0800c400;
  pcVar2 = DAT_0800c3fc;
  *(char *)(DAT_0800c400 + 2) = *DAT_0800c3fc;
  pcVar5 = DAT_0800c408;
  pcVar4 = DAT_0800c404;
  do {
    do {
      FUN_080097a4();
      FUN_0800aaa4();
    } while (*DAT_0800c40c != '\x01');
    *DAT_0800c40c = '\0';
    puVar6 = DAT_0800c410;
    uVar10 = *DAT_0800c410;
    *DAT_0800c410 = uVar10 + 1;
    if (500 < (ushort)(uVar10 + 1)) {
      *puVar6 = 0;
      *DAT_0800c414 = '\0';
      *DAT_0800c418 = 0;
      *DAT_0800c41c = 0;
      *DAT_0800c420 = 0;
    }
    puVar6 = DAT_0800c424;
    uVar10 = *DAT_0800c424;
    *DAT_0800c424 = uVar10 + 1;
    if (500 < (ushort)(uVar10 + 1)) {
      *puVar6 = 0;
      *DAT_0800c428 = 0;
    }
    if (*DAT_0800c414 == '\x01') {
      if (*pcVar4 != '\x01') {
        *pcVar4 = '\x01';
        FUN_08005bf0();
      }
      *DAT_0800c42c = 0;
      *(undefined2 *)(iVar3 + 0x10) = 0;
      *(undefined2 *)(iVar3 + 4) = 0;
      *DAT_0800c430 = 0;
    }
    else {
      if (*pcVar4 != '\0') {
        *pcVar4 = '\0';
        FUN_08006f8c();
      }
      FUN_08007090();
    }
    puVar6 = DAT_0800c434;
    if ((*pcVar5 == '\x01') &&
       (uVar10 = *DAT_0800c434, *DAT_0800c434 = uVar10 + 1, 0x14 < (ushort)(uVar10 + 1))) {
      FUN_080073f8(0);
      *puVar6 = 0;
      *pcVar5 = '\0';
    }
    puVar6 = DAT_0800c438;
    uVar10 = *DAT_0800c438;
    *DAT_0800c438 = uVar10 + 1;
    if (3 < (ushort)(uVar10 + 1)) {
      if (*(short *)(iVar3 + 0xe) == 0) {
        FUN_080098ec(*DAT_0800c444,*DAT_0800c440,*DAT_0800c43c);
        *DAT_0800c448 = 0;
      }
      else {
        *(short *)(iVar3 + 0xe) = *(short *)(iVar3 + 0xe) + -1;
      }
      *puVar6 = 0;
      *(undefined2 *)(iVar3 + 6) = 500;
      puVar6 = DAT_0800c44c;
      uVar10 = *DAT_0800c44c;
      *DAT_0800c44c = uVar10 + 1;
      if (500 < (ushort)(uVar10 + 1)) {
        *puVar6 = 0;
      }
    }
    uVar10 = *(short *)(iVar3 + 4) + 1;
    *(ushort *)(iVar3 + 4) = uVar10;
    if (3999 < uVar10) {
      if (uVar10 == 4000) {
        FUN_08006f8c();
      }
      *(undefined2 *)(iVar3 + 4) = 0xfa1;
    }
    iVar11 = FUN_08006696(DAT_0800c450,0x100);
    if (iVar11 == 1) {
      if (*(char *)(iVar3 + 1) == '\0') {
        cVar1 = *pcVar2;
        *(char *)(iVar3 + 3) = cVar1;
        if (cVar1 != '\x02') {
          *pcVar2 = '\x02';
          FUN_0800a0c0();
        }
        *(undefined *)(iVar3 + 1) = 1;
      }
      *(undefined2 *)(iVar3 + 8) = 0;
    }
    else {
      uVar10 = *(short *)(iVar3 + 8) + 1;
      *(ushort *)(iVar3 + 8) = uVar10;
      if ((500 < uVar10) && (*(undefined2 *)(iVar3 + 8) = 500, *(char *)(iVar3 + 1) == '\x01')) {
        if (*pcVar2 != *(char *)(iVar3 + 3)) {
          *pcVar2 = *(char *)(iVar3 + 3);
          FUN_0800a0c0();
        }
        *(undefined *)(iVar3 + 1) = 0;
      }
    }
    uVar12 = FUN_08006690(DAT_0800c454);
    if (uVar12 >> 0xd == 0) {
      *(undefined2 *)(iVar3 + 0xc) = 0;
      uVar10 = *(short *)(iVar3 + 10) + 1;
      *(ushort *)(iVar3 + 10) = uVar10;
      if (19999 < uVar10) {
        *(undefined2 *)(iVar3 + 10) = 20000;
      }
    }
    else {
      uVar10 = *(short *)(iVar3 + 0xc) + 1;
      *(ushort *)(iVar3 + 0xc) = uVar10;
      if (19999 < uVar10) {
        *(undefined2 *)(iVar3 + 0xc) = 20000;
      }
      *(undefined2 *)(iVar3 + 10) = 0;
    }
    FUN_08007250();
    pcVar7 = DAT_0800c458;
    if (((*DAT_0800c458 == '\x01') &&
        (uVar10 = *DAT_0800c45c, *DAT_0800c45c = uVar10 + 1, pcVar8 = DAT_0800c468,
        500 < (ushort)(uVar10 + 1))) && ((*DAT_0800c460 & 0x3f) != 0)) {
      bVar9 = *DAT_0800c464 + *DAT_0800c468;
      if (6 < bVar9) {
        bVar9 = bVar9 - 6;
      }
      if (6 < bVar9) {
        bVar9 = 0;
      }
      if (bVar9 != 0) {
        FUN_08007370();
      }
      *pcVar7 = '\0';
      *pcVar8 = '\0';
    }
  } while( true );
}

