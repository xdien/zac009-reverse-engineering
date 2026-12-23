
void FUN_0800aaa4(void)

{
  ushort uVar1;
  bool bVar2;
  short sVar3;
  byte *pbVar4;
  int iVar5;
  int iVar6;
  int iVar7;
  byte *pbVar8;
  undefined *puVar9;
  undefined *puVar10;
  undefined *puVar11;
  byte *pbVar12;
  int iVar13;
  uint uVar14;
  byte *pbVar15;
  byte bVar16;
  byte bVar17;
  char cVar18;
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
  int iVar19;
  undefined4 unaff_r4;
  undefined4 unaff_r5;
  undefined4 unaff_r6;
  uint uVar20;
  undefined4 in_lr;
  
  if (*(char *)(DAT_0800ab50 + 0x11) != '\x01') {
    return;
  }
  *(undefined *)(DAT_0800ab50 + 0x11) = 0;
  iVar13 = DAT_0800b5b0;
  pbVar12 = DAT_0800b5a8;
  puVar11 = DAT_0800b5a4;
  puVar10 = DAT_0800b5a0;
  puVar9 = DAT_0800b59c;
  pbVar8 = DAT_0800b598;
  iVar7 = DAT_0800b594;
  pbVar15 = DAT_0800b188;
  iVar6 = DAT_0800b184;
  iVar19 = DAT_0800ad28;
  iVar5 = DAT_0800ac34;
  pbVar4 = DAT_0800ab54;
  bVar17 = *DAT_0800ab54;
  uVar14 = 1;
  bVar16 = bVar17;
  do {
    bVar16 = bVar16 ^ DAT_0800ab54[uVar14];
    uVar14 = uVar14 + 1 & 0xff;
  } while (uVar14 < 5);
  if (DAT_0800ab54[5] != bVar16) {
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
  if (bVar17 != 0xa1) {
    if (bVar17 != 0xa2) {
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
    bVar17 = *(byte *)(DAT_0800b184 + 1);
    if (bVar17 != 0xe) {
      if (bVar17 < 0xf) {
        switch(bVar17) {
        default:
          goto switchD_0800ae0a_caseD_0;
        case 1:
          FUN_08009a70(0x55);
          FUN_08009a70(0x55);
          FUN_08009a70(0x55);
          FUN_08009a70(0xdd);
          iVar5 = DAT_0800b18c;
          cVar18 = '\0';
          uVar14 = 0;
          do {
            if (*(byte *)(DAT_0800b18c + (uint)*(byte *)(iVar6 + 2) * 0x10 + uVar14) - 0x21 < 0x5e)
            {
              cVar18 = cVar18 + '\x01';
            }
            uVar14 = uVar14 + 1 & 0xff;
          } while (uVar14 < 0xf);
          FUN_08009a70(cVar18 + 7U);
          FUN_08009a70(0x53);
          FUN_08009a70(0xa2);
          FUN_08009a70(1);
          FUN_08009a70(*(undefined *)(iVar6 + 2));
          bVar17 = *(byte *)(iVar6 + 2) ^ cVar18 + 7U ^ 0xf0;
          uVar14 = 0;
          do {
            if (*(byte *)(iVar5 + (uint)*(byte *)(iVar6 + 2) * 0x10 + uVar14) - 0x21 < 0x5e) {
              FUN_08009a70();
              bVar17 = bVar17 ^ *(byte *)(iVar5 + (uint)*(byte *)(iVar6 + 2) * 0x10 + uVar14);
            }
            uVar14 = uVar14 + 1 & 0xff;
          } while (uVar14 < 0xf);
          FUN_08009a70(bVar17);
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
          FUN_08009a70(*(undefined *)(iVar6 + 2));
          bVar17 = *(byte *)(iVar6 + 2);
          FUN_08009a70(*pbVar15);
          bVar16 = *pbVar15;
          FUN_08009a70(1);
          FUN_08009a70(3);
          FUN_08009a70(bVar16 ^ bVar17 ^ 0xf9 ^ 2);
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
          FUN_08009a70(*(undefined *)(iVar6 + 2));
          bVar17 = *(byte *)(iVar6 + 2);
          bVar16 = pbVar15[8];
          FUN_08009a70((ushort)bVar16);
          uVar1 = *(ushort *)(pbVar15 + 8);
          FUN_08009a70(uVar1 >> 8);
          FUN_08009a70(0);
          FUN_08009a70(0);
          FUN_08009a70(0x42);
          FUN_08009a70(0);
          FUN_08009a70(bVar17 ^ 0xff ^ (ushort)bVar16 ^ uVar1 >> 8 ^ 0x42);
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
          FUN_08009a70(*(undefined *)(iVar6 + 2));
          bVar17 = *(byte *)(iVar6 + 2);
          uVar14 = *(ushort *)(DAT_0800b190 + 0x59a) / 10;
          uVar20 = uVar14 & 0xff;
          FUN_08009a70(uVar20);
          uVar14 = uVar14 >> 8;
          FUN_08009a70(uVar14);
          FUN_08009a70(0);
          FUN_08009a70(0);
          FUN_08009a70(0x3c);
          FUN_08009a70(0);
          FUN_08009a70(bVar17 ^ 0xf8 ^ uVar20 ^ uVar14 ^ 0x3c);
          FUN_08009a70(0xa5);
          return;
        case 0xb:
          break;
        case 0xc:
          break;
        case 0xd:
        }
      }
      else if (bVar17 != 0x12) {
        if (bVar17 < 0x13) {
          if (((bVar17 == 0xf) || (bVar17 == 0x10)) || (bVar17 == 0x11)) goto LAB_0800ad54;
        }
        else {
          if (bVar17 == 0x23) {
            FUN_08009a70(0x55);
            FUN_08009a70(0x55);
            FUN_08009a70(0x55);
            FUN_08009a70(0xdd);
            FUN_08009a70(0xd);
            FUN_08009a70(0x53);
            FUN_08009a70(0xa2);
            FUN_08009a70(3);
            FUN_08009a70(*(undefined *)(iVar6 + 2));
            bVar17 = *(byte *)(iVar6 + 2);
            bVar16 = pbVar15[3];
            FUN_08009a70(bVar16);
            FUN_08009a70(0);
            FUN_08009a70(0);
            FUN_08009a70(0);
            FUN_08009a70(0x42);
            FUN_08009a70(0);
            FUN_08009a70(bVar17 ^ 0xff ^ bVar16 ^ 0x42);
            FUN_08009a70(0xa5);
            return;
          }
          if (bVar17 == 0x51) {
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
    iVar5 = DAT_0800adf0;
    FUN_08009a70(*(undefined *)(DAT_0800adf0 + 1));
    bVar17 = *(byte *)(iVar5 + 1);
    FUN_08009a70(*(undefined *)(iVar5 + 2));
    bVar16 = *(byte *)(iVar5 + 2);
    uVar14 = *(ushort *)(DAT_0800adf4 + (bVar17 - 0xb & 0xff) * 0x128 + 0xfa) / 10 & 0xff;
    FUN_08009a70(uVar14);
    FUN_08009a70(0);
    FUN_08009a70(0);
    FUN_08009a70(0);
    FUN_08009a70(0x3c);
    FUN_08009a70(0);
    FUN_08009a70((uint)bVar16 ^ bVar17 ^ 0xfc ^ uVar14 ^ 0x3c);
    FUN_08009a70(0xa5);
    return;
  }
  pbVar15 = DAT_0800b598 + 8;
  uVar1 = *(ushort *)(DAT_0800b598 + 8);
  bVar17 = *DAT_0800b598;
  bVar16 = *(byte *)(DAT_0800b594 + 3);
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
    FUN_08009a70(*(undefined *)(iVar7 + 2));
    bVar17 = *(byte *)(iVar7 + 2);
    FUN_08009a70(*(undefined *)(iVar7 + 3));
    FUN_08009a70(*(byte *)(iVar7 + 3) ^ bVar17 ^ 0xf9);
    FUN_08009a70(0xa5,extraout_r1,pbVar4,pbVar15);
    return;
  case 2:
    *DAT_0800b598 = bVar16;
    *DAT_0800b5ac = bVar16;
    FUN_08006b48(0x390,DAT_0800b598,8);
    FUN_0800a0c0(*pbVar8);
    FUN_08009a70(0x55);
    FUN_08009a70(0x55);
    FUN_08009a70(0x55);
    FUN_08009a70(0xdd);
    FUN_08009a70(8);
    FUN_08009a70(0x51);
    FUN_08009a70(0xa1);
    FUN_08009a70(2);
    FUN_08009a70(*(undefined *)(iVar7 + 2));
    bVar17 = *(byte *)(iVar7 + 2);
    FUN_08009a70(*(undefined *)(iVar7 + 3));
    FUN_08009a70(*(byte *)(iVar7 + 3) ^ bVar17 ^ 0xfa);
    FUN_08009a70(0xa5,extraout_r1_00,pbVar4,pbVar15);
    return;
  case 3:
    *(ushort *)(DAT_0800b598 + 8) = (ushort)bVar16;
    FUN_080098ec(9,0,1);
    FUN_08006b48(0x398,pbVar15,8);
    *puVar9 = 9;
    *puVar10 = 0;
    *puVar11 = 1;
    FUN_08009a70(0x55);
    FUN_08009a70(0x55);
    FUN_08009a70(0x55);
    FUN_08009a70(0xdd);
    FUN_08009a70(8);
    FUN_08009a70(0x51);
    FUN_08009a70(0xa1);
    FUN_08009a70(3);
    FUN_08009a70(*(undefined *)(iVar7 + 2));
    bVar17 = *(byte *)(iVar7 + 2);
    FUN_08009a70(*(undefined *)(iVar7 + 3));
    FUN_08009a70(*(byte *)(iVar7 + 3) ^ bVar17 ^ 0xfb);
    FUN_08009a70(0xa5,extraout_r1_01,pbVar4,pbVar15);
    return;
  case 4:
    sVar3 = ((ushort)bVar16 + (ushort)bVar16 * 4) * 2;
    *(short *)(DAT_0800b5b0 + 0x59a) = sVar3;
    *(short *)(iVar13 + 0x6c2) = sVar3;
    FUN_080098ec(4,4,0x1f);
    FUN_0800614e(2);
    FUN_080098ec(4,5,0x1f);
    *DAT_0800b5b4 = 0;
    *DAT_0800b5b8 = 1;
    *DAT_0800b5bc = 0;
    *DAT_0800b5c0 = *DAT_0800b5c0 | 0x600;
    *DAT_0800b5c4 = 1;
    *DAT_0800b5c8 = 0;
    *puVar9 = 4;
    *puVar10 = 5;
    *puVar11 = 0x1f;
    FUN_08009a70(0x55);
    FUN_08009a70(0x55);
    FUN_08009a70(0x55);
    FUN_08009a70(0xdd);
    FUN_08009a70(8);
    FUN_08009a70(0x51);
    FUN_08009a70(0xa1);
    FUN_08009a70(4);
    FUN_08009a70(*(undefined *)(iVar7 + 2));
    bVar17 = *(byte *)(iVar7 + 2);
    FUN_08009a70(*(undefined *)(iVar7 + 3));
    FUN_08009a70(*(byte *)(iVar7 + 3) ^ bVar17 ^ 0xf4);
    FUN_08009a70(0xa5,extraout_r1_02,pbVar4,pbVar15);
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
    FUN_08009a70(*(undefined *)(iVar7 + 2));
    bVar17 = *(byte *)(iVar7 + 2);
    FUN_08009a70(*pbVar12);
    FUN_08009a70(*pbVar12 ^ bVar17 ^ 0xfd);
    FUN_08009a70(0xa5,extraout_r1_03,pbVar4,pbVar15);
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
    FUN_08009a70(*(undefined *)(iVar7 + 2));
    bVar17 = *(byte *)(iVar7 + 2);
    FUN_08009a70(*pbVar12);
    FUN_08009a70(*pbVar12 ^ bVar17 ^ 0xfe);
    FUN_08009a70(0xa5,extraout_r1_04,pbVar4,pbVar15);
    return;
  case 7:
    if (uVar1 < 0x42) {
      *(ushort *)(DAT_0800b598 + 8) = uVar1 + 1;
    }
    FUN_080098ec(9,0,1);
    FUN_08006b48(0x398,pbVar15,8);
    *puVar9 = 9;
    *puVar10 = 0;
    *puVar11 = 1;
    FUN_08009a70(0x55);
    FUN_08009a70(0x55);
    FUN_08009a70(0x55);
    FUN_08009a70(0xdd);
    FUN_08009a70(9);
    FUN_08009a70(0x51);
    FUN_08009a70(0xa1);
    FUN_08009a70(7);
    FUN_08009a70(*(undefined *)(iVar7 + 2));
    bVar17 = *(byte *)(iVar7 + 2);
    bVar16 = pbVar8[8];
    FUN_08009a70((ushort)bVar16);
    uVar1 = *(ushort *)(pbVar8 + 8);
    FUN_08009a70(uVar1 >> 8);
    FUN_08009a70(bVar17 ^ 0xfe ^ (ushort)bVar16 ^ uVar1 >> 8);
    FUN_08009a70(0xa5,extraout_r1_05,pbVar4,pbVar15);
    return;
  case 8:
    if (uVar1 != 0) {
      *(ushort *)(DAT_0800b598 + 8) = uVar1 - 1;
    }
    FUN_080098ec(9,0,1);
    FUN_08006b48(0x398,pbVar15,8);
    *puVar9 = 9;
    *puVar10 = 0;
    *puVar11 = 1;
    FUN_08009a70(0x55);
    FUN_08009a70(0x55);
    FUN_08009a70(0x55);
    FUN_08009a70(0xdd);
    FUN_08009a70(9);
    FUN_08009a70(0x51);
    FUN_08009a70(0xa1);
    FUN_08009a70(8);
    FUN_08009a70(*(undefined *)(iVar7 + 2));
    bVar17 = *(byte *)(iVar7 + 2);
    bVar16 = pbVar8[8];
    FUN_08009a70((ushort)bVar16);
    uVar1 = *(ushort *)(pbVar8 + 8);
    FUN_08009a70(uVar1 >> 8);
    FUN_08009a70(bVar17 ^ 0xf1 ^ (ushort)bVar16 ^ uVar1 >> 8);
    FUN_08009a70(0xa5,extraout_r1_06,pbVar4,pbVar15);
    return;
  case 9:
    if (1 < bVar17) {
      *DAT_0800b598 = bVar17 - 1;
    }
    *DAT_0800b8a8 = *pbVar8;
    FUN_08006b48(0x390,DAT_0800b8ac,8);
    FUN_0800a0c0(*pbVar8);
    FUN_08009a70(0x55);
    FUN_08009a70(0x55);
    FUN_08009a70(0x55);
    FUN_08009a70(0xdd);
    FUN_08009a70(8);
    FUN_08009a70(0x51);
    FUN_08009a70(0xa1);
    FUN_08009a70(9);
    FUN_08009a70(*(undefined *)(iVar7 + 2));
    bVar17 = *(byte *)(iVar7 + 2);
    FUN_08009a70(*pbVar8);
    FUN_08009a70(*(byte *)(iVar7 + 3) ^ bVar17 ^ 0xf1);
    FUN_08009a70(0xa5,extraout_r1_07,pbVar4,pbVar15);
    return;
  case 10:
    if (bVar17 < 3) {
      *DAT_0800b598 = bVar17 + 1;
    }
    *DAT_0800b8a8 = *pbVar8;
    FUN_08006b48(0x390,DAT_0800b8ac,8);
    FUN_0800a0c0(*pbVar8);
    FUN_08009a70(0x55);
    FUN_08009a70(0x55);
    FUN_08009a70(0x55);
    FUN_08009a70(0xdd);
    FUN_08009a70(8);
    FUN_08009a70(0x51);
    FUN_08009a70(0xa1);
    FUN_08009a70(10);
    FUN_08009a70(*(undefined *)(iVar7 + 2));
    bVar17 = *(byte *)(iVar7 + 2);
    FUN_08009a70(*pbVar8);
    FUN_08009a70(*(byte *)(iVar7 + 3) ^ bVar17 ^ 0xf2);
    FUN_08009a70(0xa5,extraout_r1_08,pbVar4,pbVar15);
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
    bVar17 = *(char *)(DAT_0800ad28 + 1) - 0xb;
    uVar14 = (uint)bVar17;
    *(ushort *)(DAT_0800ad2c + uVar14 * 0x128 + 0xfa) =
         ((ushort)*(byte *)(DAT_0800ad28 + 3) + (ushort)*(byte *)(DAT_0800ad28 + 3) * 4) * 2;
    FUN_080098ec(4,uVar14,0x1f,pbVar15,unaff_r4,unaff_r5,unaff_r6,in_lr);
    FUN_0800614e(2);
    *DAT_0800ad30 = 0;
    *DAT_0800ad34 = 1;
    *DAT_0800ad38 = 0;
    *DAT_0800ad3c = (ushort)(0x20 << uVar14) | *DAT_0800ad3c;
    *DAT_0800ad40 = 1;
    *DAT_0800ad44 = 0;
    *DAT_0800ad48 = 4;
    *DAT_0800ad4c = bVar17;
    *DAT_0800ad50 = 0x1f;
    FUN_08009a70(0x55);
    FUN_08009a70(0x55);
    FUN_08009a70(0x55);
    FUN_08009a70(0xdd);
    FUN_08009a70(8);
    FUN_08009a70(0x51);
    FUN_08009a70(0xa1);
    FUN_08009a70(*(undefined *)(iVar19 + 1));
    bVar17 = *(byte *)(iVar19 + 1);
    FUN_08009a70(*(undefined *)(iVar19 + 2));
    bVar16 = *(byte *)(iVar19 + 2);
    FUN_08009a70(*(undefined *)(iVar19 + 3));
    FUN_08009a70(*(byte *)(iVar19 + 3) ^ bVar16 ^ bVar17 ^ 0xf0);
    FUN_08009a70(0xa5);
    return;
  case 0x13:
    bVar2 = true;
    break;
  case 0x14:
    bVar2 = false;
    break;
  case 0x15:
    bVar2 = true;
    break;
  case 0x16:
    bVar2 = false;
    break;
  case 0x17:
    bVar2 = true;
    break;
  case 0x18:
    bVar2 = false;
    break;
  case 0x19:
    bVar2 = true;
    break;
  case 0x1a:
    bVar2 = false;
    break;
  case 0x1b:
    bVar2 = true;
    break;
  case 0x1c:
    bVar2 = false;
    break;
  case 0x1d:
    bVar2 = true;
    break;
  case 0x1e:
    bVar2 = false;
    break;
  case 0x1f:
    bVar2 = true;
    break;
  case 0x20:
    bVar2 = false;
    break;
  case 0x21:
    bVar2 = true;
    break;
  case 0x22:
    bVar2 = false;
    break;
  case 0x23:
    DAT_0800b598[3] = bVar16;
    bVar17 = pbVar8[0xe];
    pbVar8[0xe] = 0;
    FUN_080098ec(9,0,1);
    FUN_0800614e(10);
    FUN_08006b48(0x390,DAT_0800b8ac,8);
    FUN_080098ec(9,0);
    FUN_0800614e(10);
    *puVar9 = 9;
    *puVar10 = 0;
    *puVar11 = 1;
    FUN_08009a70(0x55);
    FUN_08009a70(0x55);
    FUN_08009a70(0x55);
    FUN_08009a70(0xdd);
    FUN_08009a70(8);
    FUN_08009a70(0x51);
    FUN_08009a70(0xa1);
    FUN_08009a70(3);
    FUN_08009a70(*(undefined *)(iVar7 + 2));
    bVar16 = *(byte *)(iVar7 + 2);
    FUN_08009a70(*(undefined *)(iVar7 + 3));
    FUN_08009a70(*(byte *)(iVar7 + 3) ^ bVar16 ^ 0xfb);
    FUN_08009a70(0xa5);
    pbVar8[0xe] = bVar17;
    FUN_080098ec(9,0,1);
    return;
  }
  bVar17 = *(char *)(DAT_0800ac34 + 1) - 0xb;
  iVar19 = DAT_0800ac38 + (*(byte *)(DAT_0800ac34 + 1) - 0xb & 0xff) * 0x128;
  uVar14 = (uint)*(ushort *)(iVar19 + 0xfa);
  if (bVar2) {
    if (uVar14 < 600) {
      uVar14 = uVar14 + 1;
      *(short *)(iVar19 + 0xfa) = (short)uVar14;
    }
  }
  else if (uVar14 != 0) {
    uVar14 = uVar14 - 1;
    *(short *)(iVar19 + 0xfa) = (short)uVar14;
  }
  FUN_080098ec(4,(uint)bVar17,0x1f,uVar14,unaff_r4,unaff_r5,unaff_r6,in_lr);
  FUN_0800614e(2);
  *DAT_0800ac3c = 0;
  *DAT_0800ac40 = 1;
  *DAT_0800ac44 = 0;
  *DAT_0800ac48 = (ushort)(0x20 << (uint)bVar17) | *DAT_0800ac48;
  *DAT_0800ac4c = 1;
  *DAT_0800ac50 = 0;
  *DAT_0800ac54 = 4;
  *DAT_0800ac58 = bVar17;
  *DAT_0800ac5c = 0x1f;
  FUN_08009a70(0x55);
  FUN_08009a70(0x55);
  FUN_08009a70(0x55);
  FUN_08009a70(0xdd);
  FUN_08009a70(8);
  FUN_08009a70(0x51);
  FUN_08009a70(0xa1);
  FUN_08009a70(*(undefined *)(iVar5 + 1));
  bVar17 = *(byte *)(iVar5 + 1);
  FUN_08009a70(*(undefined *)(iVar5 + 2));
  bVar16 = *(byte *)(iVar5 + 2);
  FUN_08009a70(*(undefined *)(iVar5 + 3));
  FUN_08009a70(*(byte *)(iVar5 + 3) ^ bVar16 ^ bVar17 ^ 0xf0);
  FUN_08009a70(0xa5);
  return;
}

