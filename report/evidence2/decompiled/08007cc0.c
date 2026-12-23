
void FUN_08007cc0(uint *param_1)

{
  int iVar1;
  uint uVar2;
  int iVar3;
  
  iVar1 = DAT_08007d5c;
  uVar2 = *(uint *)(DAT_08007d5c + 4) & 0xc;
  if (uVar2 == 0) {
    *param_1 = DAT_08007d60;
  }
  else if (uVar2 == 4) {
    *param_1 = DAT_08007d60;
  }
  else if (uVar2 == 8) {
    iVar3 = ((*(uint *)(DAT_08007d5c + 4) & 0x3c0000) >> 0x12) + 2;
    if ((*(uint *)(DAT_08007d5c + 4) & 0x10000) == 0) {
      *param_1 = DAT_08007d68 * iVar3;
    }
    else if (*(int *)(DAT_08007d5c + 4) << 0xe < 0) {
      *param_1 = DAT_08007d68 * iVar3;
    }
    else {
      *param_1 = DAT_08007d60 * iVar3;
    }
  }
  else {
    *param_1 = DAT_08007d60;
  }
  iVar3 = DAT_08007d64;
  uVar2 = *param_1 >> *(sbyte *)(DAT_08007d64 + ((*(uint *)(iVar1 + 4) & 0xf0) >> 4));
  param_1[1] = uVar2;
  param_1[2] = uVar2 >> *(sbyte *)(iVar3 + ((*(uint *)(iVar1 + 4) & 0x700) >> 8));
  uVar2 = uVar2 >> *(sbyte *)(iVar3 + ((*(uint *)(iVar1 + 4) & 0x3800) >> 0xb));
  param_1[3] = uVar2;
  param_1[4] = uVar2 / *(byte *)(DAT_08007d64 + -4 + ((*(uint *)(iVar1 + 4) & 0xc000) >> 0xe));
  return;
}

