
void FUN_0800802c(uint param_1,int param_2,uint param_3,int param_4)

{
  byte bVar1;
  int iVar2;
  int iVar3;
  byte *pbVar4;
  undefined *puVar5;
  int iVar6;
  int iVar7;
  uint uVar8;
  int iVar9;
  int iVar10;
  uint uVar11;
  uint uVar12;
  int iVar13;
  int iVar14;
  ushort uVar15;
  int iVar16;
  
  iVar7 = DAT_080087f8;
  iVar6 = DAT_080087c8;
  iVar9 = DAT_080087c4;
  iVar3 = DAT_080087c0;
  iVar14 = DAT_080087b4;
  iVar10 = DAT_080087b0;
  pbVar4 = DAT_080087ac;
  iVar16 = DAT_080087a4;
  iVar13 = DAT_08008434;
  iVar2 = DAT_08008430;
  if (6 < param_1) {
    param_1 = 0;
  }
  uVar8 = DAT_08008430 + 0xe;
  if (param_2 == 3) {
    iVar13 = param_3 * 9;
    iVar16 = DAT_08008438 + param_3 * 0x120;
    if (param_4 == 0x77) {
      if (param_1 == 0) {
        uVar11 = 0;
        do {
          *(undefined *)(iVar2 + uVar11 + 0xe) = *(undefined *)(iVar16 + uVar11);
          uVar11 = uVar11 + 1 & 0xffff;
        } while (uVar11 < 0x120);
        *(undefined2 *)(iVar2 + 0xc) = 0x120;
      }
      uVar11 = param_1 - 1;
      if (uVar11 < 6) {
        iVar14 = FUN_08007c34(param_1);
        iVar10 = DAT_08008440;
        iVar16 = DAT_0800843c;
        if (iVar14 == 0) {
          uVar11 = 0;
          do {
            *(undefined *)(iVar2 + uVar11 + 0xe) = *(undefined *)(iVar10 + uVar11);
            if (param_3 == 0) {
              *(undefined *)(iVar2 + uVar11 + 0xe) = *(undefined *)(iVar16 + uVar11);
            }
            uVar11 = uVar11 + 1 & 0xffff;
          } while (uVar11 < 0x120);
        }
        else {
          uVar11 = FUN_08006a10(param_1 * 0x1120 + param_3 * 0x120 + 0x400 & 0xffff,uVar8,0x120);
        }
        *(undefined2 *)(iVar2 + 0xc) = 0x120;
      }
      *(undefined *)(iVar2 + 4) = 0x53;
      FUN_0800982c(uVar11,3,iVar13,uVar8);
      return;
    }
    if (param_1 - 1 < 6) {
      iVar9 = FUN_08007c34(param_1);
      iVar3 = DAT_08008440;
      iVar14 = DAT_0800843c;
      iVar10 = DAT_08008438;
      if (iVar9 == 0) {
        uVar11 = 0;
        do {
          if (param_3 == 0) {
            *(undefined *)(iVar10 + uVar11) = *(undefined *)(iVar14 + uVar11);
          }
          else {
            *(undefined *)(iVar16 + uVar11) = *(undefined *)(iVar3 + uVar11);
          }
          uVar11 = uVar11 + 1 & 0xffff;
        } while (uVar11 < 0x120);
      }
      else {
        FUN_08006a10(param_1 * 0x1120 + param_3 * 0x120 + 0x400 & 0xffff,iVar16,0x120);
      }
      *(undefined2 *)(iVar2 + 0xc) = 0x120;
    }
    else if (param_1 == 0) {
      *(undefined2 *)(DAT_08008430 + 0xc) = 0x120;
    }
    if (param_1 != 0) {
      FUN_08006b48(param_3 * 0x120 + 0x400 & 0xffff,iVar16,0x120);
    }
    pbVar4 = DAT_08008444;
    if (param_1 != *DAT_08008444) {
      *DAT_08008444 = (byte)param_1;
      FUN_08006b48(0x10,pbVar4,1);
    }
    if (*(short *)(iVar2 + 0xc) != 0x120) {
      *(undefined *)(iVar2 + 4) = 0x53;
      FUN_0800982c(*(short *)(iVar2 + 0xc),3,iVar13,uVar8);
      return;
    }
    uVar11 = 0;
    do {
      *(undefined *)(iVar2 + uVar11 + 0xe) = *(undefined *)(iVar16 + uVar11);
      puVar5 = DAT_0800844c;
      pbVar4 = DAT_08008448;
      uVar11 = uVar11 + 1 & 0xffff;
    } while (uVar11 < 0x120);
    uVar11 = (uint)*DAT_08008448;
    if (uVar11 == param_3) {
      *DAT_0800844c = 1;
      uVar15 = 0;
      do {
        FUN_080098ec(3,*pbVar4,uVar15 & 0xff);
        uVar11 = FUN_0800614e(2);
        uVar15 = uVar15 + 1;
      } while (uVar15 < 0x23);
      *puVar5 = 0;
    }
    *(undefined *)(iVar2 + 4) = 0x53;
    FUN_0800982c(uVar11,3,iVar13,uVar8);
    return;
  }
  if (param_2 == 4) {
    iVar13 = param_3 * 0x25;
    iVar16 = DAT_08008450 + param_3 * 0x128;
    if (param_4 == 0x77) {
      if (param_1 == 0) {
        uVar11 = 0;
        do {
          *(undefined *)(iVar2 + uVar11 + 0xe) = *(undefined *)(iVar16 + uVar11);
          uVar11 = uVar11 + 1 & 0xffff;
        } while (uVar11 < 0x128);
        *(undefined2 *)(iVar2 + 0xc) = 0x128;
      }
      uVar11 = param_1 - 1;
      if (uVar11 < 6) {
        iVar16 = FUN_08007c34(param_1);
        if (iVar16 == 0) {
          uVar11 = 0;
          do {
            if (param_3 == 0) {
              *(undefined *)(iVar2 + uVar11 + 0xe) = *(undefined *)(DAT_08008454 + uVar11);
            }
            else if (param_3 == 1) {
              *(undefined *)(iVar2 + uVar11 + 0xe) = *(undefined *)(DAT_08008458 + uVar11);
            }
            else if (param_3 == 2) {
              *(undefined *)(iVar2 + uVar11 + 0xe) = *(undefined *)(DAT_0800845c + uVar11);
            }
            else if (param_3 == 3) {
              *(undefined *)(iVar2 + uVar11 + 0xe) = *(undefined *)(DAT_08008460 + uVar11);
            }
            else if (param_3 == 4) {
              *(undefined *)(iVar2 + uVar11 + 0xe) = *(undefined *)(DAT_08008464 + uVar11);
            }
            else if (param_3 == 5) {
              *(undefined *)(iVar2 + uVar11 + 0xe) = *(undefined *)(DAT_08008468 + uVar11);
            }
            else if (param_3 == 6) {
              *(undefined *)(iVar2 + uVar11 + 0xe) = *(undefined *)(DAT_0800846c + uVar11);
            }
            else if (param_3 == 7) {
              *(undefined *)(iVar2 + uVar11 + 0xe) = *(undefined *)(DAT_08008470 + uVar11);
            }
            else if (param_3 == 8) {
              *(undefined *)(iVar2 + uVar11 + 0xe) = *(undefined *)(DAT_08008474 + uVar11);
            }
            else if (param_3 == 9) {
              *(undefined *)(iVar2 + uVar11 + 0xe) = *(undefined *)(DAT_08008478 + uVar11);
            }
            uVar11 = uVar11 + 1 & 0xffff;
          } while (uVar11 < 0x128);
        }
        else {
          uVar11 = FUN_08006a10(param_1 * 0x1120 + param_3 * 0x128 + 0x9a0 & 0xffff,uVar8,0x128);
        }
        *(undefined2 *)(iVar2 + 0xc) = 0x128;
      }
      *(undefined *)(iVar2 + 4) = 0x53;
      FUN_0800982c(uVar11,iVar13,param_3,uVar8);
      return;
    }
    if (param_1 - 1 < 6) {
      iVar10 = FUN_08007c34(param_1);
      if (iVar10 == 0) {
        uVar11 = 0;
        do {
          if (param_3 == 0) {
            *(undefined *)(DAT_08008450 + uVar11) = *(undefined *)(DAT_08008454 + uVar11);
          }
          else if (param_3 == 1) {
            *(undefined *)(DAT_0800847c + uVar11) = *(undefined *)(DAT_08008458 + uVar11);
          }
          else if (param_3 == 2) {
            *(undefined *)(DAT_08008480 + uVar11) = *(undefined *)(DAT_0800845c + uVar11);
          }
          else if (param_3 == 3) {
            *(undefined *)(DAT_08008484 + uVar11) = *(undefined *)(DAT_08008460 + uVar11);
          }
          else if (param_3 == 4) {
            *(undefined *)(DAT_08008488 + uVar11) = *(undefined *)(DAT_08008464 + uVar11);
          }
          else if (param_3 == 5) {
            *(undefined *)(DAT_0800848c + uVar11) = *(undefined *)(DAT_08008468 + uVar11);
          }
          else if (param_3 == 6) {
            *(undefined *)(DAT_08008490 + uVar11) = *(undefined *)(DAT_0800846c + uVar11);
          }
          else if (param_3 == 7) {
            *(undefined *)(DAT_08008494 + uVar11) = *(undefined *)(DAT_08008470 + uVar11);
          }
          else if (param_3 == 8) {
            *(undefined *)(DAT_08008498 + uVar11) = *(undefined *)(DAT_08008474 + uVar11);
          }
          else if (param_3 == 9) {
            *(undefined *)(DAT_0800849c + uVar11) = *(undefined *)(DAT_08008478 + uVar11);
          }
          uVar11 = uVar11 + 1 & 0xffff;
        } while (uVar11 < 0x128);
      }
      else {
        FUN_08006a10(param_1 * 0x1120 + param_3 * 0x128 + 0x9a0 & 0xffff,iVar16,0x128);
      }
      iVar10 = DAT_080084a0;
      if (param_3 == 7) {
        uVar11 = 0;
        iVar14 = DAT_080084a0 + param_1 * 0x10;
        do {
          *(undefined *)(iVar10 + uVar11) = *(undefined *)(iVar14 + uVar11);
          uVar11 = uVar11 + 1 & 0xffff;
        } while (uVar11 < 0xf);
        FUN_08006b48(0x80,DAT_080084a0,0xf);
        pbVar4 = DAT_08008444;
        if (*DAT_080084a4 != *DAT_08008444) {
          *DAT_08008444 = *DAT_080084a4;
          FUN_08006b48(0x10,pbVar4,1);
        }
        pbVar4 = DAT_08008444;
        if (*DAT_08008444 != param_1) {
          *DAT_08008444 = (byte)param_1;
          FUN_08006b48(0x10,pbVar4,1);
        }
      }
      *(undefined2 *)(iVar2 + 0xc) = 0x128;
    }
    else if (param_1 == 0) {
      *(undefined2 *)(DAT_08008430 + 0xc) = 0x128;
    }
    if (param_1 != 0) {
      FUN_08006b48(param_3 * 0x128 + 0x9a0 & 0xffff,iVar16,0x128);
    }
    puVar5 = DAT_080087a0;
    if (*(short *)(iVar2 + 0xc) != 0x128) {
      *(undefined *)(iVar2 + 4) = 0x53;
      FUN_0800982c(*(short *)(iVar2 + 0xc),iVar13,param_3,uVar8);
      return;
    }
    *DAT_080087a0 = 1;
    uVar15 = 0;
    do {
      FUN_080098ec(4,param_3,uVar15 & 0xff);
      FUN_0800614e(2);
      uVar15 = uVar15 + 1;
    } while (uVar15 < 0x24);
    *puVar5 = 0;
    uVar11 = 0;
    do {
      *(undefined *)(iVar2 + uVar11 + 0xe) = *(undefined *)(iVar16 + uVar11);
      uVar11 = uVar11 + 1 & 0xffff;
    } while (uVar11 < 0x128);
    *(undefined *)(iVar2 + 4) = 0x53;
    FUN_0800982c(uVar11,iVar13,param_3,uVar8);
    return;
  }
  if (param_2 != 9) {
    return;
  }
  if (param_3 == 0x15) {
    uVar11 = (uint)*DAT_080087d8;
    *(byte *)(DAT_08008430 + 0xe) = *DAT_080087d8;
    *(undefined2 *)(iVar2 + 0xc) = 1;
    goto LAB_0800853e;
  }
  if ((int)param_3 < 0x16) {
    switch(param_3) {
    case 0:
      uVar11 = 0;
      iVar13 = DAT_080087a8 + param_1 * 0x10;
      do {
        *(undefined *)(iVar2 + uVar11 + 0xe) = *(undefined *)(iVar13 + uVar11);
        uVar11 = uVar11 + 1 & 0xffff;
      } while (uVar11 < 0xf);
      *(undefined *)(iVar2 + 0x1d) = 0;
      *(undefined2 *)(iVar2 + 0xc) = 0xf;
      break;
    case 1:
      uVar11 = 0;
      iVar13 = DAT_080087a8 + param_1 * 0x10;
      do {
        *(undefined *)(iVar2 + uVar11 + 0xe) = *(undefined *)(iVar13 + uVar11);
        uVar11 = uVar11 + 1 & 0xffff;
      } while (uVar11 < 0xf);
      *(undefined *)(iVar2 + 0x1d) = 0;
      *(undefined2 *)(iVar2 + 0xc) = 0xf;
      break;
    case 2:
      uVar11 = 0;
      do {
        *(byte *)(iVar2 + uVar11 + 0xe) = pbVar4[uVar11];
        uVar12 = uVar11 + 1;
        uVar11 = uVar12 & 0xffff;
      } while (uVar11 < 8);
      *(short *)(iVar2 + 0xc) = (short)uVar12;
      break;
    case 3:
      uVar11 = 0;
      do {
        *(undefined *)(iVar2 + uVar11 + 0xe) = *(undefined *)(iVar13 + uVar11 + 8);
        uVar11 = uVar11 + 1 & 0xffff;
      } while (uVar11 < 0xe);
      uVar11 = (uint)*DAT_080087ac;
      *(byte *)(iVar2 + 0x1c) = *DAT_080087ac;
      *(undefined2 *)(iVar2 + 0xc) = 0xf;
      break;
    case 4:
      uVar11 = 0;
      do {
        *(undefined *)(iVar2 + uVar11 + 0xe) = *(undefined *)(iVar10 + uVar11);
        uVar12 = uVar11 + 1;
        uVar11 = uVar12 & 0xffff;
      } while (uVar11 < 0xb);
      *(short *)(iVar2 + 0xc) = (short)uVar12;
      break;
    case 5:
      uVar11 = 0;
      do {
        *(byte *)(iVar2 + uVar11 + 0xe) = pbVar4[uVar11 + 8];
        uVar12 = uVar11 + 1;
        uVar11 = uVar12 & 0xffff;
      } while (uVar11 < 8);
      *(short *)(iVar2 + 0xc) = (short)uVar12;
      break;
    case 6:
      uVar11 = 0;
      do {
        *(byte *)(iVar2 + uVar11 + 0xe) = pbVar4[uVar11 + 0x10];
        uVar12 = uVar11 + 1;
        uVar11 = uVar12 & 0xffff;
      } while (uVar11 < 8);
      *(short *)(iVar2 + 0xc) = (short)uVar12;
      break;
    default:
      goto switchD_08008516_caseD_5;
    case 0x10:
      uVar11 = 0;
      do {
        uVar12 = 0;
        do {
          *(undefined *)(uVar12 + uVar11 * 0x14 + iVar2 + 0xe) =
               *(undefined *)(uVar11 * 0x15 + iVar14 + uVar12);
          uVar12 = uVar12 + 1 & 0xffff;
        } while (uVar12 < 0x14);
        uVar11 = uVar11 + 1 & 0xffff;
      } while (uVar11 < 2);
      uVar11 = 0x28;
      *(undefined2 *)(iVar2 + 0xc) = 0x28;
      break;
    case 0x11:
      uVar11 = 0;
      do {
        *(undefined *)(iVar2 + uVar11 + 0xe) = *(undefined *)(iVar3 + uVar11);
        uVar12 = uVar11 + 1;
        uVar11 = uVar12 & 0xffff;
      } while (uVar11 < 0x18);
      *(short *)(iVar2 + 0xc) = (short)uVar12;
      break;
    case 0x12:
      uVar11 = 0;
      do {
        *(byte *)(iVar2 + uVar11 + 0xe) = *(byte *)(iVar9 + uVar11 * 4) ^ 0x85;
        uVar11 = uVar11 + 1 & 0xffff;
      } while (uVar11 < 8);
      uVar11 = 8;
      *(undefined2 *)(iVar2 + 0xc) = 8;
      break;
    case 0x13:
      uVar11 = 0;
      do {
        *(byte *)(iVar2 + uVar11 + 0xe) = *(byte *)(iVar6 + uVar11) ^ 0x83;
        iVar13 = DAT_080087cc;
        uVar11 = uVar11 + 1 & 0xffff;
      } while (uVar11 < 2);
      uVar11 = 0;
      do {
        *(byte *)(iVar2 + uVar11 + 0x10) = *(byte *)(iVar13 + uVar11) ^ 0x83;
        iVar16 = DAT_080087d0;
        uVar11 = uVar11 + 1 & 0xffff;
      } while (uVar11 < 2);
      uVar11 = 0;
      do {
        *(byte *)(iVar2 + uVar11 + 0x12) = *(byte *)(iVar16 + uVar11) ^ 0x83;
        uVar11 = uVar11 + 1 & 0xffff;
      } while (uVar11 < 6);
      uVar11 = 10;
      *(undefined2 *)(iVar2 + 0xc) = 10;
      break;
    case 0x14:
      uVar11 = (uint)*DAT_080087d4;
      *(byte *)(DAT_08008430 + 0xe) = *DAT_080087d4;
      *(undefined2 *)(iVar2 + 0xc) = 1;
    }
    goto LAB_0800853e;
  }
  if (param_3 == 0x27) {
    uVar11 = (uint)*DAT_080087f0;
    *(byte *)(DAT_08008430 + 0xe) = *DAT_080087f0;
    *(undefined2 *)(iVar2 + 0xc) = 1;
    goto LAB_0800853e;
  }
  if ((int)param_3 < 0x28) {
    switch(param_3) {
    case 0x22:
      uVar11 = (uint)*DAT_080087dc;
      *(byte *)(DAT_08008430 + 0xe) = *DAT_080087dc;
      *(undefined2 *)(iVar2 + 0xc) = 1;
      break;
    case 0x23:
      uVar11 = (uint)*DAT_080087e0;
      *(byte *)(DAT_08008430 + 0xe) = *DAT_080087e0;
      *(undefined2 *)(iVar2 + 0xc) = 1;
      break;
    case 0x24:
      uVar11 = (uint)*DAT_080087e4;
      *(byte *)(DAT_08008430 + 0xe) = *DAT_080087e4;
      *(undefined2 *)(iVar2 + 0xc) = 1;
      break;
    case 0x25:
      uVar11 = (uint)*DAT_080087e8;
      *(byte *)(DAT_08008430 + 0xe) = *DAT_080087e8;
      *(undefined2 *)(iVar2 + 0xc) = 1;
      break;
    case 0x26:
      uVar11 = (uint)*DAT_080087ec;
      *(byte *)(DAT_08008430 + 0xe) = *DAT_080087ec;
      *(undefined2 *)(iVar2 + 0xc) = 1;
      break;
    default:
      goto switchD_08008516_caseD_5;
    }
  }
  else {
    if (param_3 == 0x42) {
      FUN_080087fc(0,&DAT_080087b8);
      if (*(char *)(iVar16 + 0xf) != '\x01') {
        *(undefined *)(iVar2 + 4) = 0x52;
        *(undefined2 *)(iVar2 + 0xc) = 0;
        FUN_0800982c();
      }
      iVar13 = DAT_080087bc;
      uVar11 = 0;
      while( true ) {
        bVar1 = *(byte *)(iVar13 + uVar11);
        *(byte *)(iVar2 + uVar11 + 0xe) = bVar1;
        if ((0x32 < uVar11) || (bVar1 < 0x20)) break;
        uVar11 = uVar11 + 1 & 0xffff;
      }
      uVar11 = uVar11 - 7;
      *(short *)(iVar2 + 0xc) = (short)uVar11;
      goto LAB_0800853e;
    }
    if ((int)param_3 < 0x43) {
      if (param_3 == 0x34) {
        uVar11 = (uint)*DAT_080087f4;
        *(byte *)(DAT_08008430 + 0xe) = *DAT_080087f4;
        *(undefined2 *)(iVar2 + 0xc) = 1;
        goto LAB_0800853e;
      }
      if (param_3 == 0x40) {
        uVar11 = 0;
        do {
          *(undefined *)(iVar2 + uVar11 + 0xe) = *(undefined *)(iVar7 + uVar11);
          uVar12 = uVar11 + 1;
          uVar11 = uVar12 & 0xffff;
        } while (uVar11 < 0x32);
        *(short *)(iVar2 + 0xc) = (short)uVar12;
        goto LAB_0800853e;
      }
    }
    else {
      if (param_3 == 0x52) {
        uVar11 = (uint)*(byte *)(DAT_08008434 + 0x20);
        *(byte *)(DAT_08008430 + 0xe) = *(byte *)(DAT_08008434 + 0x20);
        *(undefined2 *)(iVar2 + 0xc) = 0;
        goto LAB_0800853e;
      }
      if (param_3 == 0xcc) {
        uVar11 = (uint)*(byte *)(DAT_080087a4 + 10);
        if (uVar11 == 1) {
          return;
        }
        *(undefined *)(DAT_08008430 + 0xe) = 0;
        *(undefined2 *)(iVar2 + 0xc) = 1;
        goto LAB_0800853e;
      }
    }
switchD_08008516_caseD_5:
    *(undefined2 *)(DAT_08008430 + 0xc) = 0;
    uVar11 = uVar8;
  }
LAB_0800853e:
  *(undefined *)(iVar2 + 4) = 0x53;
  FUN_0800982c(uVar11,9,param_3,uVar8);
  return;
}

