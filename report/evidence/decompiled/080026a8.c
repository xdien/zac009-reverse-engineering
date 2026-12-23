
void FUN_080026a8(ushort *param_1,ushort *param_2)

{
  ushort *puVar1;
  ushort *puVar2;
  ushort uVar3;
  
  puVar2 = DAT_08002720;
  puVar1 = DAT_0800271c;
  uVar3 = *param_1;
  if ((((param_1 == DAT_0800271c) || (param_1 == DAT_08002720)) ||
      (param_1 == (ushort *)&DAT_40000000)) ||
     (((param_1 == DAT_08002724 || (param_1 == DAT_08002728)) || (param_1 == DAT_0800272c)))) {
    uVar3 = param_2[1] | uVar3 & 0xff8f;
  }
  if ((param_1 != DAT_08002730) && (param_1 != DAT_08002734)) {
    uVar3 = param_2[3] | uVar3 & 0xfcff;
  }
  *param_1 = uVar3;
  param_1[0x16] = param_2[2];
  param_1[0x14] = *param_2;
  if ((((param_1 == puVar1) || (param_1 == puVar2)) || (param_1 == DAT_08002738)) ||
     ((param_1 == DAT_0800273c || (param_1 == DAT_08002740)))) {
    param_1[0x18] = (ushort)*(byte *)(param_2 + 4);
  }
  param_1[10] = 1;
  return;
}

