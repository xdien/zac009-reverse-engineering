
void FUN_08002f58(undefined4 param_1,int param_2,uint param_3)

{
  byte bVar1;
  byte bVar2;
  byte bVar3;
  byte bVar4;
  int iVar5;
  byte *pbVar6;
  char *pcVar7;
  uint *puVar8;
  undefined4 *puVar9;
  char cVar10;
  char *pcVar11;
  uint uVar12;
  ushort uVar13;
  uint uVar14;
  int iVar15;
  uint uVar16;
  int iVar17;
  undefined4 uVar18;
  
  uVar18 = DAT_080032a8;
  pcVar11 = DAT_080032a4;
  pbVar6 = DAT_080032a0;
  iVar15 = DAT_0800329c;
  iVar5 = DAT_08003298;
  if (param_2 != 9) {
    return;
  }
  if (param_3 == 0x36) goto LAB_0800328a;
  if ((int)param_3 < 0x37) {
    if (4 < param_3) goto LAB_08003282;
    goto LAB_0800328a;
  }
  iVar17 = DAT_08003298 + -0xd8;
  switch(param_3) {
  case 0x37:
    FUN_080011e0();
    *DAT_080032ac = 0x6c;
    FUN_08001110(0x34);
    pcVar7 = DAT_080032b0;
    *DAT_080032b0 = '\x04';
    puVar8 = DAT_080032b4;
    *DAT_080032b4 = 0;
    while( true ) {
      cVar10 = *pcVar7;
      if (*DAT_080032ac <= *puVar8) break;
      if (cVar10 != '\x04') goto LAB_08002fea;
      cVar10 = FUN_0800111c(DAT_080032b8 + *puVar8 * 0x100);
      *pcVar7 = cVar10;
      *puVar8 = *puVar8 + 1;
    }
    if (cVar10 != '\x04') {
LAB_08002fea:
      *(undefined *)(iVar5 + 4) = 0x52;
      *(undefined2 *)(iVar5 + 0xc) = 0;
      FUN_0800282c();
      FUN_08001180();
      return;
    }
    FUN_08001180();
    puVar9 = DAT_080032bc;
    *DAT_080032bc = 0;
    FUN_080021d4(DAT_080032c0,DAT_080032c0,*puVar9);
    *pcVar11 = '\x01';
    *DAT_080032c4 = (uint)DAT_080032b8;
    *pbVar6 = 0x12;
    break;
  case 0x38:
    if (*DAT_080032a4 == '\x01') {
      *DAT_080032c8 = 0;
      FUN_080011e0();
      puVar8 = DAT_080032c4;
      uVar12 = *DAT_080032c4;
      do {
        uVar16 = *puVar8;
        if ((uVar12 + 0x30 <= uVar16) || (*DAT_080032b0 != '\x04')) {
          FUN_08001180();
          goto LAB_0800328a;
        }
        uVar13 = *DAT_080032c8;
        bVar4 = *(byte *)(iVar17 + (uint)uVar13 + 0xe);
        *pbVar6 = bVar4 ^ *pbVar6;
        uVar14 = uVar13 + 1 & 0xffff;
        bVar1 = *(byte *)(iVar17 + uVar14 + 0xe);
        *pbVar6 = bVar1 ^ *pbVar6;
        uVar14 = uVar14 + 1 & 0xffff;
        bVar2 = *(byte *)(iVar17 + uVar14 + 0xe);
        *pbVar6 = bVar2 ^ *pbVar6;
        uVar14 = uVar14 + 1;
        bVar3 = *(byte *)(iVar17 + (uVar14 & 0xffff) + 0xe);
        uVar18 = CONCAT13(bVar3,CONCAT12(bVar2,CONCAT11(bVar1,bVar4)));
        *DAT_080032cc = uVar18;
        *pbVar6 = bVar3 ^ *pbVar6;
        *DAT_080032c8 = (short)uVar14 + 1;
        iVar15 = FUN_08001190(uVar16,uVar18);
        *DAT_080032b0 = (char)iVar15;
        uVar16 = *puVar8;
        *puVar8 = uVar16 + 4;
      } while ((iVar15 == 4) && (uVar16 + 4 < DAT_080032d0));
      *(undefined *)(iVar5 + 4) = 0x52;
      *(undefined2 *)(iVar5 + 0xc) = 0;
      FUN_0800282c();
      FUN_08001180();
      pcVar11 = DAT_080032a4;
LAB_08003130:
      *pcVar11 = '\0';
      return;
    }
    goto LAB_080030fc;
  case 0x39:
    if ((*DAT_080032a4 == '\x01') || (*(char *)(DAT_0800329c + 6) == '\x01')) {
      if (*DAT_080032a4 == '\x01') {
        if (*(byte *)(DAT_08003298 + -0xca) != *DAT_080032a0) {
          *(undefined *)(DAT_08003298 + 4) = 0x52;
          *(undefined2 *)(iVar5 + 0xc) = 0;
          FUN_0800282c();
          FUN_08001180();
          goto LAB_08003130;
        }
        *DAT_080032a4 = '\0';
      }
      if ((*DAT_080032b8 & DAT_080032d4) == 0x20000000) {
        *(undefined *)(iVar5 + 4) = 0x51;
        *(undefined2 *)(iVar5 + 0xc) = 0;
        FUN_0800282c();
        puVar9 = DAT_080032bc;
        *DAT_080032bc = 1;
        FUN_080021d4(DAT_080032c0,DAT_080032c0,*puVar9);
        *DAT_080032d8 = *DAT_080032d8 & 0x700 | DAT_080032dc;
        DataSynchronizationBarrier(0);
        do {
                    /* WARNING: Do nothing block with infinite loop */
        } while( true );
      }
    }
LAB_080030fc:
    *(undefined *)(iVar5 + 4) = 0x52;
    goto LAB_0800328e;
  case 0x3a:
    *(undefined *)(DAT_0800329c + 4) = 1;
    FUN_08001326(uVar18,0x10);
    FUN_0800132a(uVar18,4);
    FUN_08000e5e(0x32);
    FUN_0800132a(uVar18,0x10);
    *(undefined *)(iVar15 + 5) = 0;
    *(undefined2 *)(iVar15 + 0xe) = 0;
    do {
      FUN_080028bc(0x55,0);
      FUN_08000e5e(1);
      uVar13 = *(short *)(iVar15 + 0xe) + 1;
      *(ushort *)(iVar15 + 0xe) = uVar13;
      if (300 < uVar13) goto LAB_080031c0;
    } while (*(char *)(iVar15 + 5) != '\x01');
    *(undefined2 *)(iVar15 + 0xe) = 0;
    do {
      FUN_08002a18(0x55);
      FUN_08000e5e(1);
      uVar13 = *(short *)(iVar15 + 0xe) + 1;
      *(ushort *)(iVar15 + 0xe) = uVar13;
      if (1000 < uVar13) goto LAB_080031c0;
    } while (*(char *)(iVar15 + 5) != '\0');
    FUN_08001326(uVar18,4);
    *(undefined *)(iVar15 + 5) = 0;
    *(undefined2 *)(iVar15 + 0xe) = 0;
    do {
      FUN_080028bc(0x66,0);
      FUN_08000e5e(1);
      uVar13 = *(short *)(iVar15 + 0xe) + 1;
      *(ushort *)(iVar15 + 0xe) = uVar13;
      if (300 < uVar13) goto LAB_080031c0;
    } while (*(char *)(iVar15 + 5) != '\x01');
    *(undefined2 *)(iVar15 + 0xe) = 0;
    do {
      FUN_08002a18(0x55);
      FUN_08000e5e(1);
      uVar13 = *(short *)(iVar15 + 0xe) + 1;
      *(ushort *)(iVar15 + 0xe) = uVar13;
      if (10000 < uVar13) goto LAB_080031c0;
    } while (*(char *)(iVar15 + 5) != '\0');
    *(undefined *)(iVar15 + 6) = 1;
    break;
  case 0x3b:
    if (*(char *)(DAT_0800329c + 6) != '\x01') goto LAB_0800324a;
    *(undefined *)(DAT_0800329c + 4) = 1;
    FUN_08001326(uVar18,4);
    uVar12 = 0;
    iVar15 = DAT_08003298 + 0xd8;
    do {
      *(undefined *)(iVar15 + uVar12) = *(undefined *)(iVar17 + uVar12 + 0xe);
      uVar12 = uVar12 + 1 & 0xff;
    } while (uVar12 < 0x30);
    FUN_080028bc(0x77,0);
    break;
  default:
LAB_08003282:
    *(undefined *)(DAT_08003298 + 4) = 0x52;
    *(undefined2 *)(iVar5 + 0xc) = 0;
    FUN_0800282c();
  }
LAB_0800328a:
  *(undefined *)(iVar5 + 4) = 0x51;
LAB_0800328e:
  *(undefined2 *)(iVar5 + 0xc) = 0;
  FUN_0800282c();
  return;
LAB_080031c0:
  *(undefined2 *)(iVar15 + 0xe) = 0;
LAB_0800324a:
  *(undefined *)(iVar5 + 4) = 0x52;
  *(undefined2 *)(iVar5 + 0xc) = 0;
  FUN_0800282c();
  *(undefined *)(iVar15 + 4) = 0;
  return;
}

