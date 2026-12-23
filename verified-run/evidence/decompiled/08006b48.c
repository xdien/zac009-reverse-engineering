
void FUN_08006b48(uint param_1,int param_2,uint param_3)

{
  short sVar1;
  int iVar2;
  uint uVar3;
  uint uVar4;
  uint uVar5;
  uint uVar6;
  
  iVar2 = DAT_0800699c;
  uVar3 = param_1 & 0x3f;
  *(short *)(DAT_0800699c + 6) = (short)uVar3;
  uVar4 = 0x40 - uVar3;
  *(short *)(iVar2 + 8) = (short)uVar4;
  uVar5 = param_3 >> 6;
  *(short *)(iVar2 + 2) = (short)uVar5;
  uVar6 = param_3 & 0x3f;
  *(short *)(iVar2 + 4) = (short)uVar6;
  if (uVar3 == 0) {
    if (uVar5 == 0) {
      FUN_080067e0(param_2,uVar6,param_1);
      return;
    }
    while (*(short *)(iVar2 + 2) != 0) {
      FUN_080067e0(param_2,0x40,param_1);
      param_1 = param_1 + 0x40 & 0xffff;
      param_2 = param_2 + 0x40;
      *(short *)(iVar2 + 2) = *(short *)(iVar2 + 2) + -1;
    }
    if (*(short *)(iVar2 + 4) != 0) {
      FUN_080067e0(param_2,*(short *)(iVar2 + 4),param_1);
      return;
    }
  }
  else {
    if (uVar5 == 0) {
      if (param_3 <= uVar4) {
        FUN_080067e0(param_2,uVar6,param_1);
        return;
      }
      FUN_080067e0(param_2,uVar4,param_1);
      FUN_0800c194(10);
      FUN_080067e0((uint)*(ushort *)(iVar2 + 8) + param_2,param_3 - *(ushort *)(iVar2 + 8) & 0xffff,
                   ((param_1 >> 6) + 1) * 0x40 & 0xffff);
      return;
    }
    *(short *)(iVar2 + 2) = (short)((param_3 - uVar4 & 0xffff) >> 6);
    *(ushort *)(iVar2 + 4) = (ushort)(param_3 - uVar4) & 0x3f;
    if (uVar4 != 0) {
      FUN_080067e0(param_2,uVar4,param_1);
      param_1 = param_1 + *(ushort *)(iVar2 + 8) & 0xffff;
      param_2 = param_2 + (uint)*(ushort *)(iVar2 + 8);
    }
    while (sVar1 = *(short *)(iVar2 + 2), *(short *)(iVar2 + 2) = sVar1 + -1, sVar1 != 0) {
      FUN_080067e0(param_2,0x40,param_1);
      param_1 = param_1 + 0x40 & 0xffff;
      param_2 = param_2 + 0x40;
    }
    if (*(short *)(iVar2 + 4) != 0) {
      FUN_080067e0(param_2,*(short *)(iVar2 + 4),param_1);
      return;
    }
  }
  return;
}

