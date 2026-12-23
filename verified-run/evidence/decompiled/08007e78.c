
void FUN_08007e78(int param_1)

{
  undefined *puVar1;
  uint *puVar2;
  
  puVar1 = DAT_08007ef4;
  if (param_1 != 7) {
    *DAT_08007ef4 = (char)param_1;
  }
  puVar2 = DAT_08007ef8;
  switch(*puVar1) {
  case 0:
    FUN_08007efc();
    *puVar1 = 6;
    return;
  case 1:
    FUN_08007efc();
    *puVar1 = 4;
    return;
  case 2:
    puVar1[1] = 2;
    *puVar1 = 3;
    break;
  case 3:
    puVar1[1] = puVar1[1] + -1;
    if (puVar1[1] == '\0') {
      *puVar1 = 4;
      return;
    }
    break;
  case 4:
    *DAT_08007ef8 = *DAT_08007ef8 & 0xffff | 0x10;
    *puVar1 = 5;
    puVar1[1] = 10;
    return;
  case 5:
    puVar1[1] = puVar1[1] + -1;
    if (puVar1[1] != '\0') {
      return;
    }
    *puVar2 = *puVar2 & 0xffef;
    *puVar1 = 6;
    return;
  default:
    *puVar1 = 6;
    return;
  }
  return;
}

