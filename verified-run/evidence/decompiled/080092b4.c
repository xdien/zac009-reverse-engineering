
byte * FUN_080092b4(int param_1)

{
  byte *pbVar1;
  byte *pbVar2;
  uint uVar3;
  byte bVar4;
  
  pbVar1 = DAT_08009364;
  pbVar2 = (byte *)*DAT_08009360;
  if (param_1 == 0) {
    pbVar2[0x10] = 2;
    pbVar2[0x11] = 0;
    return (byte *)0x0;
  }
  pbVar1[0] = 0;
  pbVar1[1] = 0;
  if ((*pbVar2 & 0x7f) == 0) {
    bVar4 = pbVar2[9];
    if ((int)((uint)bVar4 << 0x1a) < 0) {
      *pbVar1 = *pbVar1 | 2;
    }
    else {
      *pbVar1 = *pbVar1 & 0xfd;
    }
    if ((int)((uint)bVar4 << 0x19) < 0) {
      *pbVar1 = *pbVar1 | 1;
    }
    else {
      *pbVar1 = *pbVar1 & 0xfe;
    }
  }
  else {
    bVar4 = *pbVar2 & 0x7f;
    if (bVar4 == 1) {
      return DAT_08009364;
    }
    if (bVar4 != 2) {
      return (byte *)0x0;
    }
    uVar3 = pbVar2[5] & 0xf;
    if ((int)((uint)pbVar2[5] << 0x18) < 0) {
      if ((uint)(*(int *)(DAT_08009368 + uVar3 * 4 + 0xc00) << 0x1a) >> 0x1e == 1) {
        *pbVar1 = *pbVar1 | 1;
      }
    }
    else if ((uint)(*(int *)(DAT_08009368 + uVar3 * 4 + 0xc00) << 0x12) >> 0x1e == 1) {
      *pbVar1 = *pbVar1 | 1;
    }
  }
  (**(code **)(*DAT_0800936c + 0x10))();
  return DAT_08009364;
}

