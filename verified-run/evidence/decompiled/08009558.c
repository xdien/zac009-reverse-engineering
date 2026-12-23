
void app_vector_44(void)

{
  byte bVar1;
  short sVar2;
  ushort uVar3;
  byte *pbVar4;
  char *pcVar5;
  ushort *puVar6;
  undefined4 uVar7;
  undefined2 uVar8;
  int iVar9;
  uint uVar10;
  
  iVar9 = FUN_0800967a(0x40000000);
  pbVar4 = DAT_08009638;
  if (iVar9 != 0) {
    bVar1 = *DAT_08009638;
    *DAT_08009638 = bVar1 + 1;
    if (4 < (byte)(bVar1 + 1)) {
      *pbVar4 = 0;
      pbVar4[1] = 1;
      if (*DAT_0800963c < 60000) {
        *DAT_0800963c = *DAT_0800963c + 1;
      }
    }
    pcVar5 = DAT_08009640;
    if (*DAT_08009640 == '\x01') {
      sVar2 = *(short *)(pbVar4 + 0xe);
      *(ushort *)(pbVar4 + 0xe) = sVar2 + 1U;
      if (59999 < (ushort)(sVar2 + 1U)) {
        pbVar4[0xe] = 0;
        pbVar4[0xf] = 0;
      }
      FUN_0800677c(*DAT_08009644);
    }
    if ((*pcVar5 == '\0') &&
       (sVar2 = *(short *)(pbVar4 + 0xc), *(ushort *)(pbVar4 + 0xc) = sVar2 + 1U,
       300 < (ushort)(sVar2 + 1U))) {
      pbVar4[0xc] = 0;
      pbVar4[0xd] = 0;
      pbVar4[6] = ~pbVar4[6];
      FUN_0800677c();
    }
    puVar6 = DAT_08009648;
    uVar3 = *DAT_08009648;
    *DAT_08009648 = uVar3 + 1;
    if (59999 < (ushort)(uVar3 + 1)) {
      *puVar6 = 60000;
    }
    uVar7 = DAT_0800964c;
    uVar10 = FUN_08006696(DAT_0800964c,0x100);
    if (uVar10 == *(ushort *)(pbVar4 + 0x10)) {
      pbVar4[0x12] = 0;
      pbVar4[0x13] = 0;
    }
    else {
      *(short *)(pbVar4 + 0x12) = *(short *)(pbVar4 + 0x12) + 1;
    }
    if (1 < *(ushort *)(pbVar4 + 0x12)) {
      uVar8 = FUN_08006696(uVar7,0x100);
      *(undefined2 *)(pbVar4 + 0x10) = uVar8;
      *DAT_08009654 =
           (ushort)*(byte *)(DAT_08009650 + 10) + (ushort)*(byte *)(DAT_08009650 + 10) * 4 + 10;
      *DAT_08009658 = 0;
    }
    FUN_0800965c(0x40000000,2);
    return;
  }
  return;
}

