
void FUN_08006634(uint param_1,int param_2)

{
  int iVar1;
  uint uVar2;
  uint uVar3;
  
  iVar1 = DAT_0800668c;
  if ((int)param_1 < 0) {
    uVar2 = *(uint *)(DAT_0800668c + 0x1c);
  }
  else {
    uVar2 = *(uint *)(DAT_0800668c + 4);
  }
  uVar3 = (param_1 & 0xffff) << ((param_1 >> 0x15 & 0xf) << 4);
  if ((param_1 << 10) >> 0x1e == 3) {
    uVar2 = uVar2 & 0xf0ffffff;
    *(uint *)(DAT_0800668c + 4) = *(uint *)(DAT_0800668c + 4) & 0xf0ffffff;
  }
  else if ((int)(param_1 << 0xb) < 0) {
    uVar2 = uVar2 & ~(3 << ((param_1 << 0xc) >> 0x1c)) | 0xf000000;
  }
  else {
    uVar2 = uVar2 & ~uVar3 | 0xf000000;
  }
  if (param_2 != 0) {
    uVar2 = uVar2 | uVar3;
  }
  if ((int)param_1 < 0) {
    *(uint *)(iVar1 + 0x1c) = uVar2;
    return;
  }
  *(uint *)(iVar1 + 4) = uVar2;
  return;
}

