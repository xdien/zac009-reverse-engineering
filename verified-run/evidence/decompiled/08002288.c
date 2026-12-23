
undefined4 FUN_08002288(void)

{
  int iVar1;
  byte *pbVar2;
  undefined4 uVar3;
  uint uVar4;
  int iVar5;
  uint uVar6;
  
  iVar1 = DAT_08002378;
  pbVar2 = (byte *)*DAT_08002370;
  if ((*pbVar2 & 0x7f) == 0) {
    pbVar2[9] = pbVar2[9] & 0xdf;
LAB_08002346:
    uVar3 = 0;
  }
  else {
    if ((((*pbVar2 & 0x7f) == 2) && (*(short *)(pbVar2 + 2) == 0)) && (pbVar2[4] == 0)) {
      uVar4 = (uint)pbVar2[5];
      uVar6 = uVar4 & 0xffffff7f;
      iVar5 = *(int *)(DAT_08002378 + uVar6 * 4 + 0xc00);
      if ((int)(uVar4 << 0x18) < 0) {
        iVar5 = ((uint)(iVar5 << 0x1a) >> 0x1e) << 4;
      }
      else {
        iVar5 = ((uint)(iVar5 << 0x12) >> 0x1e) << 0xc;
      }
      if (((uVar6 < *DAT_08002374) && (iVar5 != 0)) && (pbVar2[10] != 0)) {
        if ((int)(uVar4 << 0x18) < 0) {
          if ((uint)(*(int *)(uVar6 * 4 + DAT_08002378 + 0xc00) << 0x1a) >> 0x1e == 1) {
            FUN_080008c4(uVar6);
            FUN_08001f78(uVar6,0x30);
          }
        }
        else {
          iVar5 = uVar6 * 4 + DAT_08002378;
          if ((uint)(*(int *)(iVar5 + 0xc00) << 0x12) >> 0x1e == 1) {
            if ((pbVar2[5] & 0x7f) == 0) {
              FUN_08001ea8(0,*(undefined *)(DAT_08002380 + 0x2c));
              *(uint *)(iVar1 + 0xc00) = *(uint *)(iVar1 + 0xc00) & 0xbf8f ^ 0x3000 | 0x8080;
            }
            else {
              FUN_0800089c(uVar6);
              *(uint *)(iVar5 + 0xc00) = *(uint *)(iVar5 + 0xc00) & 0xbf8f ^ 0x3000 | 0x8080;
            }
          }
        }
        (**(code **)(*DAT_0800237c + 0x14))();
        goto LAB_08002346;
      }
    }
    uVar3 = 2;
  }
  return uVar3;
}

