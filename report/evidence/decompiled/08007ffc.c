
void thunk_FUN_08009f00(void)

{
  uint *puVar1;
  ushort *puVar2;
  byte *pbVar3;
  int iVar4;
  ushort *puVar5;
  undefined4 *puVar6;
  char *pcVar7;
  ushort uVar8;
  uint uVar9;
  int iVar10;
  int iVar11;
  
  pcVar7 = DAT_08009fac;
  puVar6 = DAT_08009fa8;
  *(short *)(DAT_08009fac + 2) = (short)*DAT_08009fa8;
  puVar5 = DAT_08009fb0;
  if ((int)((uint)(*(ushort *)(pcVar7 + 2) & *DAT_08009fb0) << 0x15) < 0) {
    *puVar6 = 0xfbff;
    (**(code **)(DAT_08009fb4 + 4))();
  }
  uVar8 = *puVar5;
  if ((int)((uint)(*(ushort *)(pcVar7 + 2) & uVar8) << 0x12) < 0) {
    *puVar6 = 0xdfff;
  }
  if ((int)((uint)(*(ushort *)(pcVar7 + 2) & uVar8) << 0x13) < 0) {
    *puVar6 = 0xefff;
    FUN_08007e78(0);
  }
  if ((int)((uint)(*(ushort *)(pcVar7 + 2) & *puVar5) << 0x14) < 0) {
    if (*PTR_DAT_08009fb8 == '\0') {
      FUN_08007e78(2);
    }
    else {
      FUN_080094ac();
    }
    *puVar6 = 0xf7ff;
  }
  uVar8 = *puVar5;
  if ((int)((uint)(*(ushort *)(pcVar7 + 2) & uVar8) << 0x16) < 0) {
    *puVar6 = 0xfdff;
    *pcVar7 = *pcVar7 + '\x01';
  }
  if ((int)((uint)(*(ushort *)(pcVar7 + 2) & uVar8) << 0x17) < 0) {
    *puVar6 = 0xfeff;
    FUN_08007e78(7);
  }
  iVar4 = DAT_08005b1c;
  pbVar3 = DAT_08005b18;
  puVar2 = DAT_08005b14;
  puVar1 = DAT_08005b10;
  if (-1 < (int)((uint)(*(ushort *)(pcVar7 + 2) & *puVar5) << 0x10)) {
    return;
  }
  do {
    while( true ) {
      puVar5 = DAT_08005b28;
      uVar9 = DAT_08005b10[0x11];
      *DAT_08005b28 = (ushort)uVar9;
      if (-1 < (int)(uVar9 << 0x10)) {
        return;
      }
      uVar8 = *puVar5;
      uVar9 = uVar8 & 0xf;
      *pbVar3 = (byte)uVar9;
      if ((uVar8 & 0xf) == 0) break;
      iVar10 = iVar4 + uVar9 * 4;
      iVar11 = *(int *)(iVar10 + 0xc00);
      if (iVar11 << 0x10 < 0) {
        *(uint *)(iVar10 + 0xc00) = *(uint *)(iVar10 + 0xc00) & 0xf8f;
        (**(code **)(DAT_08005b20 + (uVar9 - 1) * 4))();
      }
      if (iVar11 << 0x18 < 0) {
        uVar9 = (uint)*pbVar3;
        iVar10 = iVar4 + uVar9 * 4;
        *(uint *)(iVar10 + 0xc00) = *(uint *)(iVar10 + 0xc00) & 0x8f0f;
        (**(code **)(DAT_08005b24 + (uVar9 - 1) * 4))();
      }
    }
    *puVar2 = (ushort)*puVar1;
    puVar2[1] = *puVar2 & 0x30;
    *puVar2 = *puVar2 & 0x3000;
    *puVar1 = *puVar1 & 0xbfbf ^ 0x2020 | 0x8080;
    if (-1 < (int)((uint)*puVar5 << 0x1b)) {
      *puVar1 = *puVar1 & 0x8f0f;
      FUN_08006b60();
      uVar8 = (ushort)*puVar1 & 0xbfbf;
      if ((int)((uint)*puVar2 << 0x13) < 0) {
        uVar8 = uVar8 ^ 0x1000;
      }
      if ((int)((uint)*puVar2 << 0x12) < 0) {
        uVar8 = uVar8 ^ 0x2000;
      }
      if ((int)((uint)puVar2[1] << 0x1b) < 0) {
        uVar8 = uVar8 ^ 0x10;
      }
      if ((int)((uint)puVar2[1] << 0x1a) < 0) {
        uVar8 = uVar8 ^ 0x20;
      }
      *puVar1 = uVar8 | 0x8080;
      return;
    }
    if ((int)(*puVar1 << 0x14) < 0) {
      *puVar1 = *puVar1 & 0xf8f;
      FUN_08009008();
      uVar8 = (ushort)*puVar1 & 0xbfbf;
      if ((int)((uint)*puVar2 << 0x13) < 0) {
        uVar8 = uVar8 ^ 0x1000;
      }
      if ((int)((uint)*puVar2 << 0x12) < 0) {
        uVar8 = uVar8 ^ 0x2000;
      }
      if ((int)((uint)puVar2[1] << 0x1b) < 0) {
        uVar8 = uVar8 ^ 0x10;
      }
      if ((int)((uint)puVar2[1] << 0x1a) < 0) {
        uVar8 = uVar8 ^ 0x20;
      }
      *puVar1 = uVar8 | 0x8080;
      return;
    }
  } while (-1 < (int)(*puVar1 << 0x10));
  *puVar1 = *puVar1 & 0xf8f;
  FUN_08007b54();
  uVar8 = (ushort)*puVar1 & 0xbfbf;
  if ((int)((uint)*puVar2 << 0x13) < 0) {
    uVar8 = uVar8 ^ 0x1000;
  }
  if ((int)((uint)*puVar2 << 0x12) < 0) {
    uVar8 = uVar8 ^ 0x2000;
  }
  if ((int)((uint)puVar2[1] << 0x1b) < 0) {
    uVar8 = uVar8 ^ 0x10;
  }
  if ((int)((uint)puVar2[1] << 0x1a) < 0) {
    uVar8 = uVar8 ^ 0x20;
  }
  *puVar1 = uVar8 | 0x8080;
  return;
}

