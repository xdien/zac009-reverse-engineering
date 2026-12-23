
void thunk_FUN_08002dc4(void)

{
  byte bVar1;
  ushort uVar2;
  uint *puVar3;
  ushort *puVar4;
  ushort *puVar5;
  undefined4 *puVar6;
  char *pcVar7;
  ushort *puVar8;
  uint uVar9;
  int iVar10;
  int iVar11;
  uint *puVar12;
  
  pcVar7 = DAT_08002e70;
  puVar6 = DAT_08002e6c;
  *(short *)(DAT_08002e70 + 2) = (short)*DAT_08002e6c;
  puVar8 = DAT_08002e74;
  if ((int)((uint)(*(ushort *)(pcVar7 + 2) & *DAT_08002e74) << 0x15) < 0) {
    *puVar6 = 0xfbff;
    (**(code **)(DAT_08002e78 + 4))();
  }
  uVar2 = *puVar8;
  if ((int)((uint)(*(ushort *)(pcVar7 + 2) & uVar2) << 0x12) < 0) {
    *puVar6 = 0xdfff;
  }
  if ((int)((uint)(*(ushort *)(pcVar7 + 2) & uVar2) << 0x13) < 0) {
    *puVar6 = 0xefff;
    FUN_08001d20(0);
  }
  if ((int)((uint)(*(ushort *)(pcVar7 + 2) & *puVar8) << 0x14) < 0) {
    if (*DAT_08002e7c == '\0') {
      FUN_08001d20(2);
    }
    else {
      FUN_080025b0();
    }
    *puVar6 = 0xf7ff;
  }
  uVar2 = *puVar8;
  if ((int)((uint)(*(ushort *)(pcVar7 + 2) & uVar2) << 0x16) < 0) {
    *puVar6 = 0xfdff;
    *pcVar7 = *pcVar7 + '\x01';
  }
  if ((int)((uint)(*(ushort *)(pcVar7 + 2) & uVar2) << 0x17) < 0) {
    *puVar6 = 0xfeff;
    FUN_08001d20(7);
  }
  puVar5 = DAT_08000834;
  puVar4 = DAT_08000830;
  puVar3 = DAT_0800082c;
  if (-1 < (int)((uint)(*(ushort *)(pcVar7 + 2) & *puVar8) << 0x10)) {
    return;
  }
  puVar12 = DAT_0800082c + 0x11;
  do {
    while( true ) {
      uVar9 = *puVar12;
      *puVar5 = (ushort)uVar9;
      if (-1 < (int)(uVar9 << 0x10)) {
        return;
      }
      uVar2 = *puVar5;
      uVar9 = uVar2 & 0xf;
      *DAT_08000838 = (byte)uVar9;
      if ((uVar2 & 0xf) == 0) break;
      iVar10 = DAT_0800083c + uVar9 * 4;
      iVar11 = *(int *)(iVar10 + 0xc00);
      if (iVar11 << 0x10 < 0) {
        *(uint *)(iVar10 + 0xc00) = *(uint *)(iVar10 + 0xc00) & 0xf8f;
        (**(code **)(DAT_08000840 + uVar9 * 4 + -4))();
      }
      if (iVar11 << 0x18 < 0) {
        bVar1 = *DAT_08000838;
        iVar10 = DAT_0800083c + (uint)bVar1 * 4;
        *(uint *)(iVar10 + 0xc00) = *(uint *)(iVar10 + 0xc00) & 0x8f0f;
        (**(code **)(DAT_08000844 + (uint)bVar1 * 4 + -4))();
      }
    }
    *puVar4 = (ushort)*puVar3;
    puVar4[1] = *puVar4 & 0x30;
    *puVar4 = *puVar4 & 0x3000;
    *puVar3 = *puVar3 & 0xbfbf ^ 0x2020 | 0x8080;
    uVar9 = *puVar3;
    if (-1 < (int)((uint)*puVar5 << 0x1b)) {
      *puVar3 = uVar9 & 0x8f0f;
      FUN_0800154c();
      goto LAB_08000814;
    }
    if ((int)(uVar9 << 0x14) < 0) {
      *puVar3 = *puVar3 & 0xf8f;
      FUN_0800216c();
      goto LAB_08000814;
    }
  } while (-1 < (int)(uVar9 << 0x10));
  *puVar3 = *puVar3 & 0xf8f;
  FUN_080019d0();
LAB_08000814:
  uVar9 = *puVar3 & 0xbfbf;
  if ((int)((uint)*puVar4 << 0x13) < 0) {
    uVar9 = uVar9 ^ 0x1000;
  }
  if ((int)((uint)*puVar4 << 0x12) < 0) {
    uVar9 = uVar9 ^ 0x2000;
  }
  if ((int)((uint)puVar4[1] << 0x1b) < 0) {
    uVar9 = uVar9 ^ 0x10;
  }
  if ((int)((uint)puVar4[1] << 0x1a) < 0) {
    uVar9 = uVar9 ^ 0x20;
  }
  *puVar3 = uVar9 | 0x8080;
  return;
}

