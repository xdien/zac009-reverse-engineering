
void FUN_080079cc(byte *param_1)

{
  byte bVar1;
  uint uVar2;
  
  bVar1 = *param_1;
  if (param_1[3] != 0) {
    uVar2 = 0x700 - (*DAT_08007a2c & 0x700) >> 8;
    (&DAT_e000e400)[bVar1] =
         (char)(((uint)param_1[2] & 0xfU >> (uVar2 & 0xff) | (uint)param_1[1] << (4 - uVar2 & 0xff))
               << 4);
    *(int *)(&DAT_e000e100 + (uint)(*param_1 >> 5) * 4) = 1 << (*param_1 & 0x1f);
    return;
  }
  (&DAT_e000e180)[bVar1 >> 5] = 1 << (bVar1 & 0x1f);
  return;
}

