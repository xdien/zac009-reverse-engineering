
undefined4 FUN_0800091c(int param_1)

{
  code *pcVar1;
  byte *pbVar2;
  
  pbVar2 = (byte *)*DAT_08000968;
  if (((param_1 == 6) && ((*pbVar2 & 0x7f) == 1)) && (pbVar2[5] == 0)) {
    pcVar1 = DAT_0800096c;
    if ((pbVar2[2] != 0x22) && (pcVar1 = DAT_08000970, pbVar2[2] != 0x21)) {
      return 2;
    }
  }
  else {
    if ((*pbVar2 & 0x7f) != 0x21) {
      return 2;
    }
    pcVar1 = DAT_08000974;
    if (param_1 != 3) {
      return 2;
    }
  }
  if (pcVar1 == (code *)0x0) {
    return 2;
  }
  *(code **)(pbVar2 + 0x18) = pcVar1;
  pbVar2[0x12] = 0;
  pbVar2[0x13] = 0;
  (*pcVar1)();
  return 0;
}

