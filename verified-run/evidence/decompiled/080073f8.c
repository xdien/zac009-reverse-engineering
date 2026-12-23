
void FUN_080073f8(int param_1,int param_2)

{
  int iVar1;
  int iVar2;
  char *pcVar3;
  byte *pbVar4;
  uint uVar5;
  uint uVar6;
  int iVar7;
  int iVar8;
  int iVar9;
  int iVar10;
  int iVar11;
  int iVar12;
  int iVar13;
  int iVar14;
  int iVar15;
  bool bVar16;
  
  iVar1 = DAT_080077f8;
  uVar5 = param_2 * 0x1120 + 0x400;
  *(short *)(DAT_080077f8 + 0x18) = (short)uVar5;
  pbVar4 = DAT_08007804;
  pcVar3 = DAT_08007800;
  iVar2 = DAT_080077fc;
  iVar8 = DAT_080077fc + 0x128;
  iVar9 = DAT_080077fc + 0x250;
  iVar10 = DAT_080077fc + 0x378;
  iVar11 = DAT_080077fc + 0x4a0;
  iVar12 = DAT_080077fc + 0x5c8;
  iVar13 = DAT_080077fc + 0x6f0;
  iVar14 = DAT_080077fc + 0x818;
  iVar15 = DAT_080077fc + 0x940;
  iVar7 = DAT_080077fc + 0xa68;
  if (param_1 == 0) {
    uVar5 = 0;
    do {
      uVar6 = 1 << uVar5 & (uint)*(ushort *)(DAT_080077f8 + 0x14);
      if (uVar6 == 0x400) {
        if (*pcVar3 == '\0') {
          FUN_08006b48(*(short *)(DAT_080077f8 + 0x18) + 0xb68,iVar12,0x128);
        }
        else {
          FUN_08006b48((uint)*(ushort *)(DAT_080077f8 + 0x18) + (uint)*pbVar4 * 8 + 0xb68 & 0xffff,
                       iVar2 + (uint)*pbVar4 * 8 + 0x5c8,8);
        }
      }
      else if (uVar6 < 0x401) {
        if (uVar6 == 0x80) {
          if (*pcVar3 == '\0') {
            FUN_08006b48(*(short *)(DAT_080077f8 + 0x18) + 0x7f0,iVar9,0x128);
          }
          else {
            FUN_08006b48((uint)*(ushort *)(DAT_080077f8 + 0x18) + (uint)*pbVar4 * 8 + 0x7f0 & 0xffff
                         ,iVar2 + (uint)*pbVar4 * 8 + 0x250,8);
          }
        }
        else if (uVar6 < 0x81) {
          if (uVar6 == 0x20) {
            if (*pcVar3 == '\0') {
              FUN_08006b48(*(short *)(DAT_080077f8 + 0x18) + 0x5a0,DAT_080077fc,0x128);
            }
            else {
              FUN_08006b48((uint)*(ushort *)(DAT_080077f8 + 0x18) + (uint)*pbVar4 * 8 + 0x5a0 &
                           0xffff,iVar2 + (uint)*pbVar4 * 8,8);
            }
          }
          else {
            bVar16 = uVar6 == 0x40;
LAB_080074a2:
            if (bVar16) {
              if (*pcVar3 == '\0') {
                FUN_08006b48(*(short *)(DAT_080077f8 + 0x18) + 0x6c8,iVar8,0x128);
              }
              else {
                FUN_08006b48((uint)*(ushort *)(DAT_080077f8 + 0x18) + (uint)*pbVar4 * 8 + 0x6c8 &
                             0xffff,iVar2 + (uint)*pbVar4 * 8 + 0x128,8);
              }
            }
          }
        }
        else if (uVar6 == 0x100) {
          if (*pcVar3 == '\0') {
            FUN_08006b48(*(short *)(DAT_080077f8 + 0x18) + 0x918,iVar10,0x128);
          }
          else {
            FUN_08006b48((uint)*(ushort *)(DAT_080077f8 + 0x18) + (uint)*pbVar4 * 8 + 0x918 & 0xffff
                         ,iVar2 + (uint)*pbVar4 * 8 + 0x378,8);
          }
        }
        else {
          bVar16 = uVar6 == 0x200;
          if (!bVar16) goto LAB_080074a2;
          if (*pcVar3 == '\0') {
            FUN_08006b48(*(short *)(DAT_080077f8 + 0x18) + 0xa40,iVar11,0x128);
          }
          else {
            FUN_08006b48((uint)*(ushort *)(DAT_080077f8 + 0x18) + (uint)*pbVar4 * 8 + 0xa40 & 0xffff
                         ,iVar2 + (uint)*pbVar4 * 8 + 0x4a0,8);
          }
        }
      }
      else if (uVar6 == 0x800) {
        if (*pcVar3 == '\0') {
          FUN_08006b48(*(short *)(DAT_080077f8 + 0x18) + 0xc90,iVar13,0x128);
        }
        else {
          FUN_08006b48((uint)*(ushort *)(DAT_080077f8 + 0x18) + (uint)*pbVar4 * 8 + 0xc90 & 0xffff,
                       iVar2 + (uint)*pbVar4 * 8 + 0x6f0,8);
        }
      }
      else if (uVar6 == 0x1000) {
        if (*pcVar3 == '\0') {
          FUN_08006b48(*(short *)(DAT_080077f8 + 0x18) + 0xdb8,iVar14,0x128);
        }
        else {
          FUN_08006b48((uint)*(ushort *)(DAT_080077f8 + 0x18) + (uint)*pbVar4 * 8 + 0xdb8 & 0xffff,
                       iVar2 + (uint)*pbVar4 * 8 + 0x818,8);
        }
      }
      else if (uVar6 == 0x2000) {
        if (*pcVar3 == '\0') {
          FUN_08006b48(*(short *)(DAT_080077f8 + 0x18) + 0xee0,iVar15,0x128);
        }
        else {
          FUN_08006b48((uint)*(ushort *)(DAT_080077f8 + 0x18) + (uint)*pbVar4 * 8 + 0xee0 & 0xffff,
                       iVar2 + (uint)*pbVar4 * 8 + 0x940,8);
        }
      }
      else if (uVar6 == 0x4000) {
        if (*pcVar3 == '\0') {
          FUN_08006b48(*(short *)(DAT_080077f8 + 0x18) + 0x1008,iVar7,0x128);
        }
        else {
          FUN_08006b48((uint)*(ushort *)(DAT_080077f8 + 0x18) + (uint)*pbVar4 * 8 + 0x1008 & 0xffff,
                       iVar2 + (uint)*pbVar4 * 8 + 0xa68,8);
        }
      }
      uVar5 = uVar5 + 1 & 0xff;
    } while (uVar5 < 0x10);
    *(undefined2 *)(DAT_080077f8 + 0x14) = 0;
  }
  else if (param_1 == 1) {
    uVar5 = 0;
    do {
      uVar6 = 1 << uVar5 & (uint)*(ushort *)(iVar1 + 0x16);
      if (uVar6 == 0x400) {
        FUN_08006a10(*(short *)(iVar1 + 0x18) + 0xb68,iVar12,0x128);
      }
      else if (uVar6 < 0x401) {
        if (uVar6 == 0x80) {
          FUN_08006a10(*(short *)(iVar1 + 0x18) + 0x7f0,iVar9,0x128);
        }
        else if (uVar6 < 0x81) {
          if (uVar6 == 0x20) {
            FUN_08006a10(*(short *)(iVar1 + 0x18) + 0x5a0,DAT_080077fc,0x128);
          }
          else if (uVar6 == 0x40) {
            FUN_08006a10(*(short *)(iVar1 + 0x18) + 0x6c8,iVar8,0x128);
          }
        }
        else if (uVar6 == 0x100) {
          FUN_08006a10(*(short *)(iVar1 + 0x18) + 0x918,iVar10,0x128);
        }
        else if (uVar6 == 0x200) {
          FUN_08006a10(*(short *)(iVar1 + 0x18) + 0xa40,iVar11,0x128);
        }
      }
      else if (uVar6 == 0x800) {
        FUN_08006a10(*(short *)(iVar1 + 0x18) + 0xc90,iVar13,0x128);
      }
      else if (uVar6 == 0x1000) {
        FUN_08006a10(*(short *)(iVar1 + 0x18) + 0xdb8,iVar14,0x128);
      }
      else if (uVar6 == 0x2000) {
        FUN_08006a10(*(short *)(iVar1 + 0x18) + 0xee0,iVar15,0x128);
      }
      else if (uVar6 == 0x4000) {
        FUN_08006a10(*(short *)(iVar1 + 0x18) + 0x1008,iVar7,0x128);
      }
      FUN_0800614e(5);
      uVar5 = uVar5 + 1 & 0xff;
    } while (uVar5 < 0x10);
    *(undefined2 *)(iVar1 + 0x16) = 0;
    if (param_2 != 0) {
      *(char *)(iVar1 + 0xb) = (char)param_2;
      FUN_08006b48(0x10,DAT_08007998,1);
      return;
    }
  }
  else {
    if (param_1 == 2) {
      FUN_08006b48((uVar5 & 0xffff) + 0x5a0 & 0xffff,DAT_0800799c,0x128);
      FUN_0800614e(5);
      FUN_08006b48(*(short *)(iVar1 + 0x18) + 0x6c8,DAT_080079a0,0x128);
      FUN_0800614e(5);
      FUN_08006b48(*(short *)(iVar1 + 0x18) + 0x7f0,DAT_080079a4,0x128);
      FUN_0800614e(5);
      FUN_08006b48(*(short *)(iVar1 + 0x18) + 0x918,DAT_080079a8,0x128);
      FUN_0800614e(5);
      FUN_08006b48(*(short *)(iVar1 + 0x18) + 0xa40,DAT_080079ac,0x128);
      FUN_0800614e(5);
      FUN_08006b48(*(short *)(iVar1 + 0x18) + 0xb68,DAT_080079b0,0x128);
      FUN_0800614e(5);
      FUN_08006b48(*(short *)(iVar1 + 0x18) + 0xc90,DAT_080079b4,0x128);
      FUN_0800614e(5);
      FUN_08006b48(*(short *)(iVar1 + 0x18) + 0xdb8,DAT_080079b8,0x128);
      FUN_0800614e(5);
      FUN_08006b48(*(short *)(iVar1 + 0x18) + 0xee0,DAT_080079bc,0x128);
      FUN_0800614e(5);
      FUN_08006b48(*(short *)(iVar1 + 0x18) + 0x1008,DAT_080079c0,0x128);
      FUN_0800614e(5);
      return;
    }
    if (param_1 == 3) {
      FUN_08005124(DAT_080079c4,DAT_0800799c,0x128);
      FUN_08005124(iVar8,DAT_080079a0,0x128);
      FUN_08005124(iVar9,DAT_080079a4,0x128);
      FUN_08005124(iVar10,DAT_080079a8,0x128);
      FUN_08005124(iVar11,DAT_080079ac,0x128);
      FUN_08005124(iVar12,DAT_080079b0,0x128);
      FUN_08005124(iVar13,DAT_080079b4,0x128);
      FUN_08005124(iVar14,DAT_080079b8,0x128);
      FUN_08005124(iVar15,DAT_080079bc,0x128);
      FUN_08005124(iVar7,DAT_080079c0,0x128);
      return;
    }
    *(undefined2 *)(iVar1 + 0x18) = 0;
  }
  return;
}

