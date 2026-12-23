
void FUN_0800121c(uint *param_1,ushort *param_2)

{
  uint uVar1;
  uint uVar2;
  uint uVar3;
  uint uVar4;
  
  uVar3 = 0;
  uVar1 = *(byte *)((int)param_2 + 3) & 0xf;
  if ((int)((uint)*(byte *)((int)param_2 + 3) << 0x1b) < 0) {
    uVar1 = uVar1 | *(byte *)(param_2 + 1);
  }
  if (*(char *)param_2 != '\0') {
    uVar2 = *param_1;
    do {
      uVar4 = 1 << (uVar3 & 0xff);
      if ((*param_2 & uVar4) == uVar4) {
        uVar2 = uVar1 << (uVar3 << 2 & 0xff) | uVar2 & ~(0xf << (uVar3 << 2 & 0xff));
        if (*(char *)((int)param_2 + 3) == '(') {
          param_1[5] = uVar4;
        }
        else if (*(char *)((int)param_2 + 3) == 'H') {
          param_1[4] = uVar4;
        }
      }
      uVar3 = uVar3 + 1;
    } while (uVar3 < 8);
    *param_1 = uVar2;
  }
  if (0xff < *param_2) {
    uVar3 = param_1[1];
    uVar2 = 0;
    do {
      uVar4 = 1 << (uVar2 + 8 & 0xff);
      if ((*param_2 & uVar4) == uVar4) {
        uVar3 = uVar3 & ~(0xf << (uVar2 << 2 & 0xff)) | uVar1 << (uVar2 << 2 & 0xff);
        if (*(char *)((int)param_2 + 3) == '(') {
          param_1[5] = uVar4;
        }
        if (*(char *)((int)param_2 + 3) == 'H') {
          param_1[4] = uVar4;
        }
      }
      uVar2 = uVar2 + 1;
    } while (uVar2 < 8);
    param_1[1] = uVar3;
  }
  return;
}

