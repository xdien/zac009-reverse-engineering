
void FUN_08001b08(uint *param_1)

{
  int iVar1;
  int iVar2;
  uint uVar3;
  uint uVar4;
  
  iVar1 = DAT_08001b88;
  uVar4 = *(uint *)(DAT_08001b88 + 4) & 0xc;
  uVar3 = DAT_08001b8c;
  if (((uVar4 != 0) && (uVar4 != 4)) && (uVar4 == 8)) {
    if (((*(uint *)(DAT_08001b88 + 4) & 0x10000) == 0) || (*(int *)(DAT_08001b88 + 4) << 0xe < 0)) {
      uVar3 = DAT_08001b94;
    }
    uVar3 = uVar3 * (((*(uint *)(DAT_08001b88 + 4) & 0x3c0000) >> 0x12) + 2);
  }
  *param_1 = uVar3;
  iVar2 = DAT_08001b90;
  uVar3 = *param_1 >> *(sbyte *)(DAT_08001b90 + (*(uint *)(iVar1 + 4) >> 4 & 0xf));
  param_1[1] = uVar3;
  param_1[2] = uVar3 >> *(sbyte *)(iVar2 + (*(uint *)(iVar1 + 4) >> 8 & 7));
  uVar3 = uVar3 >> *(sbyte *)(iVar2 + (*(uint *)(iVar1 + 4) >> 0xb & 7));
  param_1[3] = uVar3;
  param_1[4] = uVar3 / *(byte *)(iVar2 + -4 + (*(uint *)(iVar1 + 4) >> 0xe & 3));
  return;
}

