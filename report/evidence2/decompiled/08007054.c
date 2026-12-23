
void FUN_08007054(uint param_1,int param_2,uint param_3)

{
  byte bVar1;
  uint uVar2;
  
  for (uVar2 = 0; uVar2 < param_3; uVar2 = uVar2 + 1 & 0xff) {
    bVar1 = (byte)(param_1 >> 0x18);
    if (param_1 >> 0x1c < 10) {
      *(byte *)(param_2 + uVar2 * 2) = (bVar1 >> 4) + 0x30;
    }
    else {
      *(byte *)(param_2 + uVar2 * 2) = (bVar1 >> 4) + 0x37;
    }
    param_1 = param_1 << 4;
    *(undefined *)(param_2 + uVar2 * 2 + 1) = 0;
  }
  return;
}

