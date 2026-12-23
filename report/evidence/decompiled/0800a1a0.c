
void FUN_0800a1a0(uint param_1,int param_2,uint param_3,uint param_4,uint param_5,int param_6)

{
  int iVar1;
  char cVar2;
  short sVar3;
  int iVar4;
  char *pcVar5;
  byte *pbVar6;
  undefined *puVar7;
  int iVar8;
  int iVar9;
  short *psVar10;
  undefined2 *puVar11;
  undefined2 *puVar12;
  char *pcVar13;
  char *pcVar14;
  char *pcVar15;
  char *pcVar16;
  char *pcVar17;
  char *pcVar18;
  char *pcVar19;
  undefined *puVar20;
  byte *pbVar21;
  undefined *puVar22;
  byte *pbVar23;
  undefined uVar24;
  uint uVar25;
  uint uVar26;
  byte *pbVar27;
  byte bVar28;
  byte bVar29;
  char cVar30;
  int iVar31;
  undefined4 extraout_r1;
  undefined4 extraout_r1_00;
  undefined4 extraout_r1_01;
  undefined4 extraout_r1_02;
  undefined4 extraout_r1_03;
  undefined4 extraout_r1_04;
  undefined4 extraout_r1_05;
  undefined4 extraout_r1_06;
  undefined4 extraout_r1_07;
  undefined4 extraout_r1_08;
  int iVar32;
  ushort uVar33;
  ushort uVar34;
  undefined4 uVar35;
  bool bVar36;
  bool bVar37;
  undefined local_68 [60];
  undefined4 local_2c;
  int local_28;
  
  pcVar19 = DAT_0800aa7c;
  pcVar18 = DAT_0800aa78;
  pcVar17 = DAT_0800aa74;
  pcVar16 = DAT_0800aa70;
  pcVar15 = DAT_0800aa6c;
  pcVar14 = DAT_0800aa68;
  pcVar13 = DAT_0800aa64;
  pcVar5 = DAT_0800aa5c;
  iVar9 = DAT_0800aa40;
  iVar8 = DAT_0800aa30;
  iVar32 = DAT_0800aa2c;
  iVar31 = DAT_0800a5c0;
  pbVar6 = DAT_0800a5bc;
  iVar4 = DAT_0800a5b4;
  if (6 < param_1) {
    param_1 = 0;
  }
  cVar30 = *DAT_0800a5b8;
  if (param_2 == 3) {
    if (5 < param_3) {
      return;
    }
    if (0x23 < param_4) {
      return;
    }
    local_28 = param_3 * 9;
    if (param_1 == 0) {
      if ((cVar30 != '\0') || (iVar31 = FUN_08007c34(0), iVar31 == 0)) {
        pcVar5 = DAT_0800a5b8;
        *DAT_0800a5b8 = '\0';
        FUN_08006b48(0x10,pcVar5,1);
        iVar31 = DAT_0800a5c4;
        uVar25 = 0;
        iVar32 = DAT_0800a5c0 + 0x4e;
        do {
          *(undefined *)(iVar31 + uVar25) = *(undefined *)(iVar32 + uVar25);
          uVar25 = uVar25 + 1 & 0xffff;
        } while (uVar25 < 6);
        for (; uVar25 < 0xf; uVar25 = uVar25 + 1 & 0xffff) {
          *(undefined *)(iVar31 + uVar25) = 0;
        }
        FUN_08006b48(0x80,DAT_0800a5c4,0xf);
      }
      iVar31 = DAT_0800a5c8 + local_28 * 0x20;
      for (uVar25 = 0; puVar7 = DAT_0800a5cc, uVar25 < param_5; uVar25 = uVar25 + 1 & 0xffff) {
        *(undefined *)(iVar31 + param_4 * 8 + uVar25) = *(undefined *)(iVar4 + uVar25 + 0xe);
      }
      if (param_4 != 0x23) {
        uVar34 = (ushort)(1 << (param_3 & 0xff));
        if (param_5 < 9) {
          FUN_080098ec(3,*pbVar6,param_4);
          *DAT_0800a5d0 = 0;
          *DAT_0800a5d4 = 1;
          *DAT_0800a5d8 = 0;
          *DAT_0800a5dc = uVar34 | *DAT_0800a5dc;
          *DAT_0800a5e0 = 1;
          *DAT_0800a5e4 = 0;
          *DAT_0800a5e8 = 3;
          *DAT_0800a5ec = *pbVar6;
          *DAT_0800a5f0 = (char)param_4;
        }
        else {
          *DAT_0800a5cc = 1;
          if (*pbVar6 == param_3) {
            uVar33 = 0;
            do {
              FUN_080098ec(3,*pbVar6,uVar33 & 0xff);
              FUN_0800614e(2);
              uVar33 = uVar33 + 1;
            } while (uVar33 < 0x23);
          }
          *puVar7 = 0;
          *DAT_0800a5d0 = 0;
          *DAT_0800a5d4 = 1;
          *DAT_0800a5d8 = 0;
          *DAT_0800a5dc = uVar34 | *DAT_0800a5dc;
        }
      }
    }
    else if (param_1 - 1 < 0x14) {
      FUN_08006b48(param_1 * 0x1120 + param_3 * 0x120 + 0x400 & 0xffff,DAT_0800a5b4 + 0xe,0x120);
      FUN_0800614e(5);
    }
    *(undefined *)(iVar4 + 0x1a4) = 0x51;
    *(undefined2 *)(iVar4 + 0x1ac) = 0;
    FUN_0800982c();
    return;
  }
  if (param_2 == 4) {
    bVar37 = 9 < param_3;
    bVar36 = param_3 == 10;
    do {
      if (bVar37 && !bVar36) {
        return;
      }
      bVar37 = 0x23 < param_4;
      bVar36 = param_4 == 0x24;
    } while (0x24 < param_4);
    if (param_1 == 0) {
      if ((cVar30 != '\0') || (iVar31 = FUN_08007c34(0), iVar31 == 0)) {
        pcVar5 = DAT_0800a5b8;
        *DAT_0800a5b8 = '\0';
        FUN_08006b48(0x10,pcVar5,1);
        iVar31 = DAT_0800a5c4;
        uVar25 = 0;
        iVar32 = DAT_0800a5c0 + 0x4e;
        do {
          *(undefined *)(iVar31 + uVar25) = *(undefined *)(iVar32 + uVar25);
          uVar25 = uVar25 + 1 & 0xffff;
        } while (uVar25 < 6);
        for (; uVar25 < 0xf; uVar25 = uVar25 + 1 & 0xffff) {
          *(undefined *)(iVar31 + uVar25) = 0;
        }
        FUN_08006b48(0x80,DAT_0800a5c4,0xf);
      }
      iVar31 = DAT_0800a5f4 + param_3 * 0x128;
      for (uVar25 = 0; puVar7 = DAT_0800a5cc, uVar25 < param_5; uVar25 = uVar25 + 1 & 0xffff) {
        *(undefined *)(iVar31 + param_4 * 8 + uVar25) = *(undefined *)(iVar4 + uVar25 + 0xe);
      }
      if (param_4 != 0x24) {
        uVar34 = (ushort)(0x20 << (param_3 & 0xff));
        if (param_5 < 9) {
          if (param_6 == 1) {
            *DAT_0800a5cc = 1;
            FUN_080098ec(4,param_3,param_4);
            *puVar7 = 0;
          }
          else {
            FUN_080098ec(4,param_3,param_4);
          }
          *DAT_0800a5d0 = 0;
          *DAT_0800a5d4 = 1;
          *DAT_0800a5d8 = 0;
          *DAT_0800a5dc = uVar34 | *DAT_0800a5dc;
          *DAT_0800a5e0 = 1;
          *DAT_0800a5e4 = 0;
          *DAT_0800a5e8 = 4;
          *DAT_0800a5ec = (byte)param_3;
          *DAT_0800a5f0 = (char)param_4;
        }
        else {
          *DAT_0800a5cc = 1;
          uVar33 = 0;
          do {
            FUN_080098ec(4,param_3,uVar33 & 0xff);
            FUN_0800614e(2);
            uVar33 = uVar33 + 1;
          } while (uVar33 < 0x24);
          *puVar7 = 0;
          *DAT_0800a5d0 = 0;
          *DAT_0800a5d4 = 1;
          *DAT_0800a5d8 = 0;
          *DAT_0800a5dc = uVar34 | *DAT_0800a5dc;
        }
      }
    }
    else if (param_1 - 1 < 0x14) {
      FUN_08006b48(param_1 * 0x1120 + param_3 * 0x128 + 0x9a0 & 0xffff,DAT_0800a5b4 + 0xe,0x128);
      FUN_0800614e(5);
    }
    *(undefined *)(iVar4 + 0x1a4) = 0x51;
    *(undefined2 *)(iVar4 + 0x1ac) = 0;
    FUN_0800982c();
    return;
  }
  if (param_2 != 9) {
    return;
  }
  cVar2 = *(char *)(DAT_0800a5b4 + 0xe);
  if (param_3 == 0x24) {
    *DAT_0800aa70 = cVar2;
    FUN_08006b48(0x344,pcVar16,1);
    goto LAB_0800a9b8;
  }
  if ((int)param_3 < 0x25) {
    bVar37 = SBORROW4(param_3,0x11);
    iVar1 = param_3 - 0x11;
    bVar36 = param_3 == 0x11;
    do {
      if (bVar36) goto LAB_0800a9b8;
      if (!bVar36 && iVar1 < 0 == bVar37) {
        if (param_3 == 0x15) {
          *DAT_0800aa64 = cVar2;
          FUN_08006b48(0x14,pcVar13,1);
          goto LAB_0800a9b8;
        }
        if (0x15 < (int)param_3) {
          bVar36 = param_3 == 0x18;
          goto LAB_0800a4dc;
        }
        if (param_3 == 0x12) {
          uVar25 = 0;
          do {
            *(uint *)(iVar8 + uVar25 * 4) = *(byte *)(iVar4 + uVar25 + 0xe) ^ 0x85;
            uVar25 = uVar25 + 1 & 0xffff;
          } while (uVar25 < 8);
          FUN_08006554();
          FUN_08006464(0x34);
          iVar31 = DAT_0800aa34;
          uVar24 = FUN_08006470(DAT_0800aa34);
          puVar7 = DAT_0800aa38;
          *DAT_0800aa38 = uVar24;
          uVar25 = 0;
          do {
            uVar24 = FUN_080064f8(iVar31 + uVar25 * 4,*(undefined4 *)(iVar8 + uVar25 * 4));
            *puVar7 = uVar24;
            uVar25 = uVar25 + 1 & 0xffff;
          } while (uVar25 < 8);
          FUN_080064e8();
        }
        else {
          if (param_3 == 0x13) {
            uVar25 = 0;
            do {
              *(byte *)(iVar9 + uVar25) = *(byte *)(iVar4 + uVar25 + 0xe) ^ 0x83;
              puVar12 = DAT_0800aa50;
              puVar11 = DAT_0800aa4c;
              puVar7 = DAT_0800aa48;
              psVar10 = DAT_0800aa44;
              uVar25 = uVar25 + 1 & 0xffff;
            } while (uVar25 < 2);
            sVar3 = *(short *)(iVar31 + 0x28);
            if (sVar3 == 0) {
              *DAT_0800aa44 = 0;
              *puVar12 = 0;
              *puVar11 = 0;
              FUN_08006b48(0x353,DAT_0800aa4c,2);
              FUN_08006b48(0x324,DAT_0800aa44,2);
              FUN_08006b48(0x326,DAT_0800aa50,2);
              *puVar7 = 0;
              FUN_08006b48(0x328,DAT_0800aa48,1);
            }
            else {
              *DAT_0800aa54 = 0;
              *psVar10 = sVar3;
              uVar25 = 0;
              do {
                *(byte *)((int)puVar12 + uVar25) = *(byte *)(iVar4 + uVar25 + 0x10) ^ 0x83;
                iVar31 = DAT_0800aa58;
                uVar25 = uVar25 + 1 & 0xffff;
              } while (uVar25 < 2);
              uVar25 = 0;
              do {
                *(byte *)(iVar31 + uVar25) = *(byte *)(iVar4 + uVar25 + 0x12) ^ 0x83;
                uVar25 = uVar25 + 1 & 0xffff;
              } while (uVar25 < 6);
              *puVar7 = 1;
              *puVar11 = 0;
              FUN_08006b48(0x353,DAT_0800aa4c,2);
              FUN_08006b48(0x324,DAT_0800aa44,2);
              FUN_08006b48(0x326,DAT_0800aa50,2);
              FUN_08006b48(0x334,DAT_0800aa58,6);
              FUN_08006b48(0x328,DAT_0800aa48,1);
            }
            goto LAB_0800a9b8;
          }
          bVar36 = param_3 == 0x14;
          if (!bVar36) goto LAB_0800a4c2;
          *DAT_0800aa5c = cVar2;
          FUN_08006b48(0x13,pcVar5,1);
          *DAT_0800aa60 = 0;
        }
        goto LAB_0800a9b8;
      }
      bVar37 = SBORROW4(param_3,4);
      iVar1 = param_3 - 4;
      bVar36 = param_3 == 4;
    } while (bVar36);
    if ((int)param_3 < 5) {
      if (param_3 == 0) {
        uVar25 = 0;
        iVar31 = DAT_0800a5c4 + param_1 * 0x10;
        do {
          *(undefined *)(iVar31 + uVar25) = *(undefined *)(iVar4 + uVar25 + 0xe);
          uVar25 = uVar25 + 1 & 0xffff;
        } while (uVar25 < 0xf);
        FUN_08006b48(param_1 * 0x10 + 0x80,iVar31,0xf);
      }
      else if (param_3 == 1) {
        uVar25 = 0;
        iVar31 = DAT_0800a5c4 + param_1 * 0x10;
        do {
          *(undefined *)(iVar31 + uVar25) = *(undefined *)(iVar4 + uVar25 + 0xe);
          uVar25 = uVar25 + 1 & 0xffff;
        } while (uVar25 < 0xf);
        FUN_08006b48(param_1 * 0x10 + 0x80,iVar31,0xf);
      }
      else if (param_3 == 2) {
        *(byte *)(DAT_0800a5c0 + 0xb) = *DAT_0800a5bc;
        *(byte *)(iVar31 + 0xc) = pbVar6[1];
        uVar25 = 0;
        do {
          pbVar6[uVar25] = *(byte *)(iVar4 + uVar25 + 0xe);
          uVar25 = uVar25 + 1 & 0xffff;
        } while (uVar25 < 8);
        FUN_08006b48(0x390,DAT_0800a5bc,8);
        if ((*pbVar6 == *(byte *)(iVar31 + 0xb)) && (pbVar6[1] == *(byte *)(iVar31 + 0xc))) {
          FUN_080098ec(9,0);
          FUN_0800614e(5);
        }
        else {
          FUN_0800a0c0();
          *DAT_0800aa18 = *pbVar6;
        }
      }
      goto LAB_0800a9b8;
    }
    if (param_3 == 5) {
      uVar25 = 0;
      do {
        pbVar6[uVar25 + 8] = *(byte *)(iVar4 + uVar25 + 0xe);
        uVar25 = uVar25 + 1 & 0xffff;
      } while (uVar25 < 8);
      FUN_080098ec(9,0,1);
      FUN_08006b48(0x398,DAT_0800aa1c,8);
      *DAT_0800aa20 = 9;
      *DAT_0800aa24 = 0;
      *DAT_0800aa28 = 1;
      goto LAB_0800a9b8;
    }
    if (param_3 == 6) {
      uVar25 = 0;
      do {
        pbVar6[uVar25 + 0x10] = *(byte *)(iVar4 + uVar25 + 0xe);
        uVar25 = uVar25 + 1 & 0xffff;
      } while (uVar25 < 8);
      FUN_0800614e(5);
      FUN_080098ec(9,0,2);
      FUN_08006b48(0x3a0,DAT_0800aa1c + 8,8);
      goto LAB_0800a9b8;
    }
    bVar36 = param_3 == 0x10;
LAB_0800a4c2:
    if (bVar36) {
      uVar25 = 0;
      do {
        uVar26 = 0;
        do {
          *(undefined *)(uVar25 * 0x15 + iVar32 + uVar26) =
               *(undefined *)(uVar26 + uVar25 * 0x14 + iVar4 + 0xe);
          uVar26 = uVar26 + 1 & 0xffff;
        } while (uVar26 < 0x10);
        uVar25 = uVar25 + 1 & 0xffff;
      } while (uVar25 < 2);
      uVar25 = 0;
      do {
        FUN_08006b48(uVar25 * 0x14 + 0x40 & 0xffff,uVar25 * 0x15 + iVar32,0x14);
        uVar25 = uVar25 + 1 & 0xffff;
      } while (uVar25 < 2);
    }
LAB_0800a9b8:
    *(undefined *)(iVar4 + 0x1a4) = 0x51;
    *(undefined2 *)(iVar4 + 0x1ac) = 0;
    FUN_0800982c();
    return;
  }
  bVar36 = param_3 == 0x38;
  if (bVar36) goto LAB_0800a4dc;
  if ((int)param_3 < 0x39) {
    if (param_3 == 0x34) {
      if (cVar2 != cVar30) {
        *DAT_0800a5b8 = cVar2;
        FUN_08006b48(0x10,DAT_0800aa80,1);
      }
      goto LAB_0800a9b8;
    }
    if ((int)param_3 < 0x35) {
      if (param_3 == 0x25) {
        *DAT_0800aa74 = cVar2;
        FUN_08006b48(0x345,pcVar17,1);
        goto LAB_0800a9b8;
      }
      if (param_3 == 0x26) {
        *DAT_0800aa78 = cVar2;
        FUN_08006b48(0x346,pcVar18,1);
        goto LAB_0800a9b8;
      }
      bVar36 = param_3 == 0x27;
      if (bVar36) {
        *DAT_0800aa7c = cVar2;
        FUN_08006b48(0x347,pcVar19,1);
        goto LAB_0800a9b8;
      }
    }
    else {
      bVar36 = param_3 == 0x35;
      if (bVar36) goto LAB_0800a4dc;
      bVar36 = param_3 == 0x36;
      if (bVar36) {
        *DAT_0800aa84 = 1;
        FUN_0800907c(DAT_0800aa88 + -4,DAT_0800aa88,1);
        *(undefined *)(iVar4 + 0x1a4) = 0x51;
        *(undefined2 *)(iVar4 + 0x1ac) = 0;
        FUN_0800982c();
        FUN_0800614e(10);
        FUN_08007a58();
        goto LAB_0800a95e;
      }
    }
    goto LAB_0800a4c2;
  }
  if (param_3 == 0x42) {
    if (0x32 < param_5) {
      param_5 = 0x32;
    }
    for (uVar25 = 0; uVar25 < param_5; uVar25 = uVar25 + 1 & 0xffff) {
      local_68[uVar25] = *(undefined *)(DAT_0800a5b4 + uVar25 + 0xe);
    }
    local_68[uVar25] = 0;
    FUN_080087fc(0,local_68,1);
    if (*(char *)(iVar31 + 0xf) != '\x01') {
      *(undefined *)(iVar4 + 0x1a4) = 0x52;
      *(undefined2 *)(iVar4 + 0x1ac) = 0;
      FUN_0800982c();
      return;
    }
    goto LAB_0800a9b8;
  }
  if ((int)param_3 < 0x43) {
    bVar36 = param_3 == 0x39;
    if (!bVar36) {
      if (param_3 == 0x40) {
LAB_0800a95e:
        iVar31 = DAT_0800aa8c;
        uVar25 = 0;
        do {
          *(undefined *)(iVar31 + uVar25) = *(undefined *)(iVar4 + uVar25 + 0xe);
          puVar11 = DAT_0800aa94;
          puVar7 = DAT_0800aa90;
          uVar25 = uVar25 + 1 & 0xffff;
        } while (uVar25 < 0x32);
        uVar34 = 0;
        do {
          puVar20 = DAT_0800aa98;
          if (param_6 == 1) {
            *DAT_0800aa98 = 1;
            FUN_080098ec(4,uVar34 & 0xff,0x1f);
            FUN_0800614e(5);
            *puVar20 = 0;
          }
          else {
            FUN_080098ec(4,uVar34 & 0xff,0x1f);
          }
          *puVar7 = 1;
          *puVar11 = 0;
          *DAT_0800aa20 = 4;
          *DAT_0800aa24 = (char)uVar34;
          *DAT_0800aa28 = 0x1f;
          uVar34 = uVar34 + 1;
        } while (uVar34 < 6);
        FUN_08006b48(0x355,DAT_0800aa8c,0x32);
        goto LAB_0800a9b8;
      }
      bVar36 = param_3 == 0x41;
      if (bVar36) {
        FUN_080087fc(0,DAT_0800aa3c,1);
        if (*(char *)(iVar31 + 0xf) != '\x01') {
          *(undefined *)(iVar4 + 0x1a4) = 0x52;
          *(undefined2 *)(iVar4 + 0x1ac) = 0;
          FUN_0800982c();
          return;
        }
        FUN_0800614e(7000);
        goto LAB_0800a9b8;
      }
      goto LAB_0800a4c2;
    }
LAB_0800a4dc:
    if (bVar36) goto LAB_0800a9b8;
    if (param_3 == 0x22) {
      *DAT_0800aa68 = cVar2;
      FUN_08006b48(0x342,pcVar14,1);
      goto LAB_0800a9b8;
    }
    bVar36 = param_3 == 0x23;
    if (bVar36) {
      *DAT_0800aa6c = cVar2;
      FUN_08006b48(0x343,pcVar15,1);
      goto LAB_0800a9b8;
    }
    goto LAB_0800a4c2;
  }
  bVar36 = param_3 == 0x43;
  if ((bVar36) || (bVar36 = param_3 == 0x45, bVar36)) goto LAB_0800a4dc;
  bVar36 = param_3 == 0x60;
  if (!bVar36) goto LAB_0800a4c2;
  local_2c = 0xff;
  FUN_08006b48(1,&local_2c);
  FUN_08006b48(2,&local_2c,1);
  FUN_08006b48(3,&local_2c,1);
  *(undefined *)(iVar4 + 0x1a4) = 0x51;
  *(undefined2 *)(iVar4 + 0x1ac) = 0;
  FUN_0800982c();
  FUN_0800614e(0x32);
  uVar35 = 0x800aaa5;
  FUN_08007a58();
  if (*(char *)(DAT_0800ab50 + 0x11) != '\x01') {
    return;
  }
  *(undefined *)(DAT_0800ab50 + 0x11) = 0;
  iVar9 = DAT_0800b5b0;
  pbVar23 = DAT_0800b5a8;
  puVar22 = DAT_0800b5a4;
  puVar20 = DAT_0800b5a0;
  puVar7 = DAT_0800b59c;
  pbVar21 = DAT_0800b598;
  iVar8 = DAT_0800b594;
  pbVar27 = DAT_0800b188;
  iVar32 = DAT_0800b184;
  iVar31 = DAT_0800ad28;
  iVar4 = DAT_0800ac34;
  pbVar6 = DAT_0800ab54;
  bVar29 = *DAT_0800ab54;
  uVar25 = 1;
  bVar28 = bVar29;
  do {
    bVar28 = bVar28 ^ DAT_0800ab54[uVar25];
    uVar25 = uVar25 + 1 & 0xff;
  } while (uVar25 < 5);
  if (DAT_0800ab54[5] != bVar28) {
    FUN_08009a70(0x55);
    FUN_08009a70(0x55);
    FUN_08009a70(0x55);
    FUN_08009a70(0xdd);
    FUN_08009a70(4);
    FUN_08009a70(0x52);
    FUN_08009a70(0x56);
    FUN_08009a70(0xa5);
    return;
  }
  if (bVar29 != 0xa1) {
    if (bVar29 != 0xa2) {
      FUN_08009a70(0x55);
      FUN_08009a70(0x55);
      FUN_08009a70(0x55);
      FUN_08009a70(0xdd);
      FUN_08009a70(4);
      FUN_08009a70(0x52);
      FUN_08009a70(0x56);
      FUN_08009a70(0xa5);
      return;
    }
    bVar29 = *(byte *)(DAT_0800b184 + 1);
    if (bVar29 != 0xe) {
      if (bVar29 < 0xf) {
        switch(bVar29) {
        default:
          goto switchD_0800ae0a_caseD_0;
        case 1:
          FUN_08009a70(0x55);
          FUN_08009a70(0x55);
          FUN_08009a70(0x55);
          FUN_08009a70(0xdd);
          iVar4 = DAT_0800b18c;
          cVar30 = '\0';
          uVar25 = 0;
          do {
            if (*(byte *)(DAT_0800b18c + (uint)*(byte *)(iVar32 + 2) * 0x10 + uVar25) - 0x21 < 0x5e)
            {
              cVar30 = cVar30 + '\x01';
            }
            uVar25 = uVar25 + 1 & 0xff;
          } while (uVar25 < 0xf);
          FUN_08009a70(cVar30 + 7U);
          FUN_08009a70(0x53);
          FUN_08009a70(0xa2);
          FUN_08009a70(1);
          FUN_08009a70(*(undefined *)(iVar32 + 2));
          bVar29 = *(byte *)(iVar32 + 2) ^ cVar30 + 7U ^ 0xf0;
          uVar25 = 0;
          do {
            if (*(byte *)(iVar4 + (uint)*(byte *)(iVar32 + 2) * 0x10 + uVar25) - 0x21 < 0x5e) {
              FUN_08009a70();
              bVar29 = bVar29 ^ *(byte *)(iVar4 + (uint)*(byte *)(iVar32 + 2) * 0x10 + uVar25);
            }
            uVar25 = uVar25 + 1 & 0xff;
          } while (uVar25 < 0xf);
          FUN_08009a70(bVar29);
          FUN_08009a70(0xa5);
          return;
        case 2:
          FUN_08009a70(0x55);
          FUN_08009a70(0x55);
          FUN_08009a70(0x55);
          FUN_08009a70(0xdd);
          FUN_08009a70(10);
          FUN_08009a70(0x53);
          FUN_08009a70(0xa2);
          FUN_08009a70(2);
          FUN_08009a70(*(undefined *)(iVar32 + 2));
          bVar29 = *(byte *)(iVar32 + 2);
          FUN_08009a70(*pbVar27);
          bVar28 = *pbVar27;
          FUN_08009a70(1);
          FUN_08009a70(3);
          FUN_08009a70(bVar28 ^ bVar29 ^ 0xf9 ^ 2);
          FUN_08009a70(0xa5);
          return;
        case 3:
          FUN_08009a70(0x55);
          FUN_08009a70(0x55);
          FUN_08009a70(0x55);
          FUN_08009a70(0xdd);
          FUN_08009a70(0xd);
          FUN_08009a70(0x53);
          FUN_08009a70(0xa2);
          FUN_08009a70(3);
          FUN_08009a70(*(undefined *)(iVar32 + 2));
          bVar29 = *(byte *)(iVar32 + 2);
          bVar28 = pbVar27[8];
          FUN_08009a70((ushort)bVar28);
          uVar34 = *(ushort *)(pbVar27 + 8);
          FUN_08009a70(uVar34 >> 8);
          FUN_08009a70(0);
          FUN_08009a70(0);
          FUN_08009a70(0x42);
          FUN_08009a70(0);
          FUN_08009a70(bVar29 ^ 0xff ^ (ushort)bVar28 ^ uVar34 >> 8 ^ 0x42);
          FUN_08009a70(0xa5);
          return;
        case 4:
          FUN_08009a70(0x55);
          FUN_08009a70(0x55);
          FUN_08009a70(0x55);
          FUN_08009a70(0xdd);
          FUN_08009a70(0xd);
          FUN_08009a70(0x53);
          FUN_08009a70(0xa2);
          FUN_08009a70(4);
          FUN_08009a70(*(undefined *)(iVar32 + 2));
          bVar29 = *(byte *)(iVar32 + 2);
          uVar25 = *(ushort *)(DAT_0800b190 + 0x59a) / 10;
          uVar26 = uVar25 & 0xff;
          FUN_08009a70(uVar26);
          uVar25 = uVar25 >> 8;
          FUN_08009a70(uVar25);
          FUN_08009a70(0);
          FUN_08009a70(0);
          FUN_08009a70(0x3c);
          FUN_08009a70(0);
          FUN_08009a70(bVar29 ^ 0xf8 ^ uVar26 ^ uVar25 ^ 0x3c);
          FUN_08009a70(0xa5);
          return;
        case 0xb:
          break;
        case 0xc:
          break;
        case 0xd:
        }
      }
      else if (bVar29 != 0x12) {
        if (bVar29 < 0x13) {
          if (((bVar29 == 0xf) || (bVar29 == 0x10)) || (bVar29 == 0x11)) goto LAB_0800ad54;
        }
        else {
          if (bVar29 == 0x23) {
            FUN_08009a70(0x55);
            FUN_08009a70(0x55);
            FUN_08009a70(0x55);
            FUN_08009a70(0xdd);
            FUN_08009a70(0xd);
            FUN_08009a70(0x53);
            FUN_08009a70(0xa2);
            FUN_08009a70(3);
            FUN_08009a70(*(undefined *)(iVar32 + 2));
            bVar29 = *(byte *)(iVar32 + 2);
            bVar28 = pbVar27[3];
            FUN_08009a70(bVar28);
            FUN_08009a70(0);
            FUN_08009a70(0);
            FUN_08009a70(0);
            FUN_08009a70(0x42);
            FUN_08009a70(0);
            FUN_08009a70(bVar29 ^ 0xff ^ bVar28 ^ 0x42);
            FUN_08009a70(0xa5);
            return;
          }
          if (bVar29 == 0x51) {
            FUN_08009a70(0x55);
            FUN_08009a70(0x55);
            FUN_08009a70(0x55);
            FUN_08009a70(0xdd);
            FUN_08009a70(5);
            FUN_08009a70(0x51);
            FUN_08009a70(0x53);
            FUN_08009a70(7);
            FUN_08009a70(0xa5);
            return;
          }
        }
switchD_0800ae0a_caseD_0:
        FUN_08009a70(0x55);
        FUN_08009a70(0x55);
        FUN_08009a70(0x55);
        FUN_08009a70(0xdd);
        FUN_08009a70(4);
        FUN_08009a70(0x52);
        FUN_08009a70(0x56);
        FUN_08009a70(0xa5);
        return;
      }
    }
LAB_0800ad54:
    FUN_08009a70(0x55);
    FUN_08009a70(0x55);
    FUN_08009a70(0x55);
    FUN_08009a70(0xdd);
    FUN_08009a70(0xd);
    FUN_08009a70(0x53);
    FUN_08009a70(0xa2);
    iVar4 = DAT_0800adf0;
    FUN_08009a70(*(undefined *)(DAT_0800adf0 + 1));
    bVar29 = *(byte *)(iVar4 + 1);
    FUN_08009a70(*(undefined *)(iVar4 + 2));
    bVar28 = *(byte *)(iVar4 + 2);
    uVar25 = *(ushort *)(DAT_0800adf4 + (bVar29 - 0xb & 0xff) * 0x128 + 0xfa) / 10 & 0xff;
    FUN_08009a70(uVar25);
    FUN_08009a70(0);
    FUN_08009a70(0);
    FUN_08009a70(0);
    FUN_08009a70(0x3c);
    FUN_08009a70(0);
    FUN_08009a70((uint)bVar28 ^ bVar29 ^ 0xfc ^ uVar25 ^ 0x3c);
    FUN_08009a70(0xa5);
    return;
  }
  pbVar27 = DAT_0800b598 + 8;
  uVar34 = *(ushort *)(DAT_0800b598 + 8);
  bVar29 = *DAT_0800b598;
  bVar28 = *(byte *)(DAT_0800b594 + 3);
  switch(*(undefined *)(DAT_0800b594 + 1)) {
  default:
    return;
  case 1:
    FUN_08007370();
    FUN_08009a70(0x55);
    FUN_08009a70(0x55);
    FUN_08009a70(0x55);
    FUN_08009a70(0xdd);
    FUN_08009a70(8);
    FUN_08009a70(0x51);
    FUN_08009a70(0xa1);
    FUN_08009a70(1);
    FUN_08009a70(*(undefined *)(iVar8 + 2));
    bVar29 = *(byte *)(iVar8 + 2);
    FUN_08009a70(*(undefined *)(iVar8 + 3));
    FUN_08009a70(*(byte *)(iVar8 + 3) ^ bVar29 ^ 0xf9);
    FUN_08009a70(0xa5,extraout_r1,pbVar6,pbVar27);
    return;
  case 2:
    *DAT_0800b598 = bVar28;
    *DAT_0800b5ac = bVar28;
    FUN_08006b48(0x390,DAT_0800b598,8);
    FUN_0800a0c0(*pbVar21);
    FUN_08009a70(0x55);
    FUN_08009a70(0x55);
    FUN_08009a70(0x55);
    FUN_08009a70(0xdd);
    FUN_08009a70(8);
    FUN_08009a70(0x51);
    FUN_08009a70(0xa1);
    FUN_08009a70(2);
    FUN_08009a70(*(undefined *)(iVar8 + 2));
    bVar29 = *(byte *)(iVar8 + 2);
    FUN_08009a70(*(undefined *)(iVar8 + 3));
    FUN_08009a70(*(byte *)(iVar8 + 3) ^ bVar29 ^ 0xfa);
    FUN_08009a70(0xa5,extraout_r1_00,pbVar6,pbVar27);
    return;
  case 3:
    *(ushort *)(DAT_0800b598 + 8) = (ushort)bVar28;
    FUN_080098ec(9,0,1);
    FUN_08006b48(0x398,pbVar27,8);
    *puVar7 = 9;
    *puVar20 = 0;
    *puVar22 = 1;
    FUN_08009a70(0x55);
    FUN_08009a70(0x55);
    FUN_08009a70(0x55);
    FUN_08009a70(0xdd);
    FUN_08009a70(8);
    FUN_08009a70(0x51);
    FUN_08009a70(0xa1);
    FUN_08009a70(3);
    FUN_08009a70(*(undefined *)(iVar8 + 2));
    bVar29 = *(byte *)(iVar8 + 2);
    FUN_08009a70(*(undefined *)(iVar8 + 3));
    FUN_08009a70(*(byte *)(iVar8 + 3) ^ bVar29 ^ 0xfb);
    FUN_08009a70(0xa5,extraout_r1_01,pbVar6,pbVar27);
    return;
  case 4:
    sVar3 = ((ushort)bVar28 + (ushort)bVar28 * 4) * 2;
    *(short *)(DAT_0800b5b0 + 0x59a) = sVar3;
    *(short *)(iVar9 + 0x6c2) = sVar3;
    FUN_080098ec(4,4,0x1f);
    FUN_0800614e(2);
    FUN_080098ec(4,5,0x1f);
    *DAT_0800b5b4 = 0;
    *DAT_0800b5b8 = 1;
    *DAT_0800b5bc = 0;
    *DAT_0800b5c0 = *DAT_0800b5c0 | 0x600;
    *DAT_0800b5c4 = 1;
    *DAT_0800b5c8 = 0;
    *puVar7 = 4;
    *puVar20 = 5;
    *puVar22 = 0x1f;
    FUN_08009a70(0x55);
    FUN_08009a70(0x55);
    FUN_08009a70(0x55);
    FUN_08009a70(0xdd);
    FUN_08009a70(8);
    FUN_08009a70(0x51);
    FUN_08009a70(0xa1);
    FUN_08009a70(4);
    FUN_08009a70(*(undefined *)(iVar8 + 2));
    bVar29 = *(byte *)(iVar8 + 2);
    FUN_08009a70(*(undefined *)(iVar8 + 3));
    FUN_08009a70(*(byte *)(iVar8 + 3) ^ bVar29 ^ 0xf4);
    FUN_08009a70(0xa5,extraout_r1_02,pbVar6,pbVar27);
    return;
  case 5:
    FUN_08007370(*DAT_0800b5a8 - 1);
    FUN_08009a70(0x55);
    FUN_08009a70(0x55);
    FUN_08009a70(0x55);
    FUN_08009a70(0xdd);
    FUN_08009a70(8);
    FUN_08009a70(0x51);
    FUN_08009a70(0xa1);
    FUN_08009a70(5);
    FUN_08009a70(*(undefined *)(iVar8 + 2));
    bVar29 = *(byte *)(iVar8 + 2);
    FUN_08009a70(*pbVar23);
    FUN_08009a70(*pbVar23 ^ bVar29 ^ 0xfd);
    FUN_08009a70(0xa5,extraout_r1_03,pbVar6,pbVar27);
    return;
  case 6:
    FUN_08007370(*DAT_0800b5a8 + 1);
    FUN_08009a70(0x55);
    FUN_08009a70(0x55);
    FUN_08009a70(0x55);
    FUN_08009a70(0xdd);
    FUN_08009a70(8);
    FUN_08009a70(0x51);
    FUN_08009a70(0xa1);
    FUN_08009a70(6);
    FUN_08009a70(*(undefined *)(iVar8 + 2));
    bVar29 = *(byte *)(iVar8 + 2);
    FUN_08009a70(*pbVar23);
    FUN_08009a70(*pbVar23 ^ bVar29 ^ 0xfe);
    FUN_08009a70(0xa5,extraout_r1_04,pbVar6,pbVar27);
    return;
  case 7:
    if (uVar34 < 0x42) {
      *(ushort *)(DAT_0800b598 + 8) = uVar34 + 1;
    }
    FUN_080098ec(9,0,1);
    FUN_08006b48(0x398,pbVar27,8);
    *puVar7 = 9;
    *puVar20 = 0;
    *puVar22 = 1;
    FUN_08009a70(0x55);
    FUN_08009a70(0x55);
    FUN_08009a70(0x55);
    FUN_08009a70(0xdd);
    FUN_08009a70(9);
    FUN_08009a70(0x51);
    FUN_08009a70(0xa1);
    FUN_08009a70(7);
    FUN_08009a70(*(undefined *)(iVar8 + 2));
    bVar29 = *(byte *)(iVar8 + 2);
    bVar28 = pbVar21[8];
    FUN_08009a70((ushort)bVar28);
    uVar34 = *(ushort *)(pbVar21 + 8);
    FUN_08009a70(uVar34 >> 8);
    FUN_08009a70(bVar29 ^ 0xfe ^ (ushort)bVar28 ^ uVar34 >> 8);
    FUN_08009a70(0xa5,extraout_r1_05,pbVar6,pbVar27);
    return;
  case 8:
    if (uVar34 != 0) {
      *(ushort *)(DAT_0800b598 + 8) = uVar34 - 1;
    }
    FUN_080098ec(9,0,1);
    FUN_08006b48(0x398,pbVar27,8);
    *puVar7 = 9;
    *puVar20 = 0;
    *puVar22 = 1;
    FUN_08009a70(0x55);
    FUN_08009a70(0x55);
    FUN_08009a70(0x55);
    FUN_08009a70(0xdd);
    FUN_08009a70(9);
    FUN_08009a70(0x51);
    FUN_08009a70(0xa1);
    FUN_08009a70(8);
    FUN_08009a70(*(undefined *)(iVar8 + 2));
    bVar29 = *(byte *)(iVar8 + 2);
    bVar28 = pbVar21[8];
    FUN_08009a70((ushort)bVar28);
    uVar34 = *(ushort *)(pbVar21 + 8);
    FUN_08009a70(uVar34 >> 8);
    FUN_08009a70(bVar29 ^ 0xf1 ^ (ushort)bVar28 ^ uVar34 >> 8);
    FUN_08009a70(0xa5,extraout_r1_06,pbVar6,pbVar27);
    return;
  case 9:
    if (1 < bVar29) {
      *DAT_0800b598 = bVar29 - 1;
    }
    *DAT_0800b8a8 = *pbVar21;
    FUN_08006b48(0x390,DAT_0800b8ac,8);
    FUN_0800a0c0(*pbVar21);
    FUN_08009a70(0x55);
    FUN_08009a70(0x55);
    FUN_08009a70(0x55);
    FUN_08009a70(0xdd);
    FUN_08009a70(8);
    FUN_08009a70(0x51);
    FUN_08009a70(0xa1);
    FUN_08009a70(9);
    FUN_08009a70(*(undefined *)(iVar8 + 2));
    bVar29 = *(byte *)(iVar8 + 2);
    FUN_08009a70(*pbVar21);
    FUN_08009a70(*(byte *)(iVar8 + 3) ^ bVar29 ^ 0xf1);
    FUN_08009a70(0xa5,extraout_r1_07,pbVar6,pbVar27);
    return;
  case 10:
    if (bVar29 < 3) {
      *DAT_0800b598 = bVar29 + 1;
    }
    *DAT_0800b8a8 = *pbVar21;
    FUN_08006b48(0x390,DAT_0800b8ac,8);
    FUN_0800a0c0(*pbVar21);
    FUN_08009a70(0x55);
    FUN_08009a70(0x55);
    FUN_08009a70(0x55);
    FUN_08009a70(0xdd);
    FUN_08009a70(8);
    FUN_08009a70(0x51);
    FUN_08009a70(0xa1);
    FUN_08009a70(10);
    FUN_08009a70(*(undefined *)(iVar8 + 2));
    bVar29 = *(byte *)(iVar8 + 2);
    FUN_08009a70(*pbVar21);
    FUN_08009a70(*(byte *)(iVar8 + 3) ^ bVar29 ^ 0xf2);
    FUN_08009a70(0xa5,extraout_r1_08,pbVar6,pbVar27);
    return;
  case 0xb:
    goto LAB_0800ac60;
  case 0xc:
    goto LAB_0800ac60;
  case 0xd:
    goto LAB_0800ac60;
  case 0xe:
    goto LAB_0800ac60;
  case 0xf:
    goto LAB_0800ac60;
  case 0x10:
    goto LAB_0800ac60;
  case 0x11:
    goto LAB_0800ac60;
  case 0x12:
LAB_0800ac60:
    bVar29 = *(char *)(DAT_0800ad28 + 1) - 0xb;
    uVar25 = (uint)bVar29;
    *(ushort *)(DAT_0800ad2c + uVar25 * 0x128 + 0xfa) =
         ((ushort)*(byte *)(DAT_0800ad28 + 3) + (ushort)*(byte *)(DAT_0800ad28 + 3) * 4) * 2;
    FUN_080098ec(4,uVar25,0x1f,pbVar27,param_5,0,0x60,uVar35);
    FUN_0800614e(2);
    *DAT_0800ad30 = 0;
    *DAT_0800ad34 = 1;
    *DAT_0800ad38 = 0;
    *DAT_0800ad3c = (ushort)(0x20 << uVar25) | *DAT_0800ad3c;
    *DAT_0800ad40 = 1;
    *DAT_0800ad44 = 0;
    *DAT_0800ad48 = 4;
    *DAT_0800ad4c = bVar29;
    *DAT_0800ad50 = 0x1f;
    FUN_08009a70(0x55);
    FUN_08009a70(0x55);
    FUN_08009a70(0x55);
    FUN_08009a70(0xdd);
    FUN_08009a70(8);
    FUN_08009a70(0x51);
    FUN_08009a70(0xa1);
    FUN_08009a70(*(undefined *)(iVar31 + 1));
    bVar29 = *(byte *)(iVar31 + 1);
    FUN_08009a70(*(undefined *)(iVar31 + 2));
    bVar28 = *(byte *)(iVar31 + 2);
    FUN_08009a70(*(undefined *)(iVar31 + 3));
    FUN_08009a70(*(byte *)(iVar31 + 3) ^ bVar28 ^ bVar29 ^ 0xf0);
    FUN_08009a70(0xa5);
    return;
  case 0x13:
    bVar36 = true;
    break;
  case 0x14:
    bVar36 = false;
    break;
  case 0x15:
    bVar36 = true;
    break;
  case 0x16:
    bVar36 = false;
    break;
  case 0x17:
    bVar36 = true;
    break;
  case 0x18:
    bVar36 = false;
    break;
  case 0x19:
    bVar36 = true;
    break;
  case 0x1a:
    bVar36 = false;
    break;
  case 0x1b:
    bVar36 = true;
    break;
  case 0x1c:
    bVar36 = false;
    break;
  case 0x1d:
    bVar36 = true;
    break;
  case 0x1e:
    bVar36 = false;
    break;
  case 0x1f:
    bVar36 = true;
    break;
  case 0x20:
    bVar36 = false;
    break;
  case 0x21:
    bVar36 = true;
    break;
  case 0x22:
    bVar36 = false;
    break;
  case 0x23:
    DAT_0800b598[3] = bVar28;
    bVar29 = pbVar21[0xe];
    pbVar21[0xe] = 0;
    FUN_080098ec(9,0,1);
    FUN_0800614e(10);
    FUN_08006b48(0x390,DAT_0800b8ac,8);
    FUN_080098ec(9,0);
    FUN_0800614e(10);
    *puVar7 = 9;
    *puVar20 = 0;
    *puVar22 = 1;
    FUN_08009a70(0x55);
    FUN_08009a70(0x55);
    FUN_08009a70(0x55);
    FUN_08009a70(0xdd);
    FUN_08009a70(8);
    FUN_08009a70(0x51);
    FUN_08009a70(0xa1);
    FUN_08009a70(3);
    FUN_08009a70(*(undefined *)(iVar8 + 2));
    bVar28 = *(byte *)(iVar8 + 2);
    FUN_08009a70(*(undefined *)(iVar8 + 3));
    FUN_08009a70(*(byte *)(iVar8 + 3) ^ bVar28 ^ 0xfb);
    FUN_08009a70(0xa5);
    pbVar21[0xe] = bVar29;
    FUN_080098ec(9,0,1);
    return;
  }
  bVar29 = *(char *)(DAT_0800ac34 + 1) - 0xb;
  iVar31 = DAT_0800ac38 + (*(byte *)(DAT_0800ac34 + 1) - 0xb & 0xff) * 0x128;
  uVar25 = (uint)*(ushort *)(iVar31 + 0xfa);
  if (bVar36) {
    if (uVar25 < 600) {
      uVar25 = uVar25 + 1;
      *(short *)(iVar31 + 0xfa) = (short)uVar25;
    }
  }
  else if (uVar25 != 0) {
    uVar25 = uVar25 - 1;
    *(short *)(iVar31 + 0xfa) = (short)uVar25;
  }
  FUN_080098ec(4,(uint)bVar29,0x1f,uVar25,param_5,0,0x60,uVar35);
  FUN_0800614e(2);
  *DAT_0800ac3c = 0;
  *DAT_0800ac40 = 1;
  *DAT_0800ac44 = 0;
  *DAT_0800ac48 = (ushort)(0x20 << (uint)bVar29) | *DAT_0800ac48;
  *DAT_0800ac4c = 1;
  *DAT_0800ac50 = 0;
  *DAT_0800ac54 = 4;
  *DAT_0800ac58 = bVar29;
  *DAT_0800ac5c = 0x1f;
  FUN_08009a70(0x55);
  FUN_08009a70(0x55);
  FUN_08009a70(0x55);
  FUN_08009a70(0xdd);
  FUN_08009a70(8);
  FUN_08009a70(0x51);
  FUN_08009a70(0xa1);
  FUN_08009a70(*(undefined *)(iVar4 + 1));
  bVar29 = *(byte *)(iVar4 + 1);
  FUN_08009a70(*(undefined *)(iVar4 + 2));
  bVar28 = *(byte *)(iVar4 + 2);
  FUN_08009a70(*(undefined *)(iVar4 + 3));
  FUN_08009a70(*(byte *)(iVar4 + 3) ^ bVar28 ^ bVar29 ^ 0xf0);
  FUN_08009a70(0xa5);
  return;
}

