
void FUN_08000720(uint param_1,ushort *param_2,byte *param_3)

{
  byte bVar1;
  uint uVar2;
  int iVar3;
  int iVar4;
  ushort *unaff_r4;
  uint *unaff_r5;
  uint unaff_r6;
  uint unaff_r7;
  uint unaff_r8;
  ushort *unaff_r9;
  int *unaff_r10;
  uint unaff_r11;
  char in_ZR;
  
  do {
    *param_3 = (byte)param_1;
    if (in_ZR == '\0') {
      iVar3 = DAT_0800083c + param_1 * 4;
      iVar4 = *(int *)(iVar3 + 0xc00);
      if (iVar4 << 0x10 < 0) {
        *(uint *)(iVar3 + 0xc00) = *(uint *)(iVar3 + 0xc00) & unaff_r8;
        (**(code **)(DAT_08000840 + param_1 * 4 + -4))();
      }
      if (iVar4 << 0x18 < 0) {
        bVar1 = *DAT_08000838;
        iVar3 = DAT_0800083c + (uint)bVar1 * 4;
        *(uint *)(iVar3 + 0xc00) = *(uint *)(iVar3 + 0xc00) & unaff_r11;
        (**(code **)(DAT_08000844 + (uint)bVar1 * 4 + -4))();
      }
    }
    else {
      *unaff_r4 = (ushort)*unaff_r5;
      unaff_r4[1] = *unaff_r4 & 0x30;
      *unaff_r4 = *unaff_r4 & 0x3000;
      *unaff_r5 = *unaff_r5 & unaff_r6 ^ 0x2020 | unaff_r7;
      uVar2 = *unaff_r5;
      if (-1 < (int)((uint)*param_2 << 0x1b)) {
        *unaff_r5 = uVar2 & unaff_r11;
        FUN_0800154c();
LAB_08000814:
        uVar2 = *unaff_r5 & unaff_r6;
        if ((int)((uint)*unaff_r4 << 0x13) < 0) {
          uVar2 = uVar2 ^ 0x1000;
        }
        if ((int)((uint)*unaff_r4 << 0x12) < 0) {
          uVar2 = uVar2 ^ 0x2000;
        }
        if ((int)((uint)unaff_r4[1] << 0x1b) < 0) {
          uVar2 = uVar2 ^ 0x10;
        }
        if ((int)((uint)unaff_r4[1] << 0x1a) < 0) {
          uVar2 = uVar2 ^ 0x20;
        }
        *unaff_r5 = uVar2 | unaff_r7;
        return;
      }
      if ((int)(uVar2 << 0x14) < 0) {
        *unaff_r5 = *unaff_r5 & unaff_r8;
        FUN_0800216c();
        goto LAB_08000814;
      }
      if ((int)(uVar2 << 0x10) < 0) {
        *unaff_r5 = *unaff_r5 & unaff_r8;
        FUN_080019d0();
        goto LAB_08000814;
      }
    }
    iVar3 = *unaff_r10;
    *unaff_r9 = (ushort)iVar3;
    if (-1 < iVar3 << 0x10) {
      return;
    }
    param_1 = *unaff_r9 & 0xf;
    in_ZR = (*unaff_r9 & 0xf) == 0;
    param_2 = unaff_r9;
    param_3 = DAT_08000838;
  } while( true );
}

