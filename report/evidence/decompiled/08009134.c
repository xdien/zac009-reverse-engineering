
undefined4 FUN_08009134(void)

{
  int iVar1;
  byte *pbVar2;
  undefined4 uVar3;
  uint uVar4;
  int iVar5;
  uint uVar6;
  
  iVar1 = DAT_08009238;
  pbVar2 = (byte *)*DAT_08009230;
  if ((*pbVar2 & 0x7f) == 0) {
    pbVar2[9] = pbVar2[9] & 0xdf;
    uVar3 = 0;
  }
  else if ((*pbVar2 & 0x7f) == 2) {
    if ((*(short *)(pbVar2 + 2) == 0) && (pbVar2[4] == 0)) {
      uVar4 = (uint)pbVar2[5];
      uVar6 = uVar4 & 0xffffff7f;
      if ((int)(uVar4 << 0x18) < 0) {
        iVar5 = ((uint)(*(int *)(DAT_08009238 + uVar6 * 4 + 0xc00) << 0x1a) >> 0x1e) << 4;
      }
      else {
        iVar5 = ((uint)(*(int *)(DAT_08009238 + uVar6 * 4 + 0xc00) << 0x12) >> 0x1e) << 0xc;
      }
      if (((uVar6 < *DAT_08009234) && (iVar5 != 0)) && (pbVar2[10] != 0)) {
        if ((int)(uVar4 << 0x18) < 0) {
          if ((uint)(*(int *)(DAT_08009238 + uVar6 * 4 + 0xc00) << 0x1a) >> 0x1e == 1) {
            FUN_08005ba8(uVar6);
            FUN_08008ba0(uVar6,0x30);
          }
        }
        else {
          iVar5 = DAT_08009238 + uVar6 * 4;
          if ((uint)(*(int *)(iVar5 + 0xc00) << 0x12) >> 0x1e == 1) {
            if ((pbVar2[5] & 0x7f) == 0) {
              FUN_08008ac8(0,*(undefined *)(DAT_08009240 + 0x2c));
              *(uint *)(iVar1 + 0xc00) = *(uint *)(iVar1 + 0xc00) & 0xbf8f ^ 0x3000 | 0x8080;
            }
            else {
              FUN_08005b80(uVar6);
              *(uint *)(iVar5 + 0xc00) = *(uint *)(iVar5 + 0xc00) & 0xbf8f ^ 0x3000 | 0x8080;
            }
          }
        }
        (**(code **)(*DAT_0800923c + 0x14))();
        uVar3 = 0;
      }
      else {
        uVar3 = 2;
      }
    }
    else {
      uVar3 = 2;
    }
  }
  else {
    uVar3 = 2;
  }
  return uVar3;
}

