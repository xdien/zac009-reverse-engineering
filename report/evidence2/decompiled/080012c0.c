
void FUN_080012c0(uint param_1,int param_2)

{
  uint uVar1;
  int iVar2;
  uint uVar3;
  uint uVar4;
  
  iVar2 = DAT_08001314;
  if ((int)param_1 < 0) {
    uVar3 = *(uint *)(DAT_08001314 + 0x1c);
  }
  else {
    uVar3 = *(uint *)(DAT_08001314 + 4);
  }
  uVar4 = (param_1 & 0xffff) << ((param_1 >> 0x15 & 0xf) << 4);
  if ((param_1 << 10) >> 0x1e == 3) {
    uVar3 = uVar3 & 0xf0ffffff;
    *(uint *)(DAT_08001314 + 4) = *(uint *)(DAT_08001314 + 4) & 0xf0ffffff;
  }
  else {
    uVar1 = uVar4;
    if ((int)(param_1 << 0xb) < 0) {
      uVar1 = 3 << ((param_1 << 0xc) >> 0x1c);
    }
    uVar3 = uVar3 & ~uVar1 | 0xf000000;
  }
  if (param_2 != 0) {
    uVar3 = uVar3 | uVar4;
  }
  if (-1 < (int)param_1) {
    *(uint *)(iVar2 + 4) = uVar3;
    return;
  }
  *(uint *)(iVar2 + 0x1c) = uVar3;
  return;
}

