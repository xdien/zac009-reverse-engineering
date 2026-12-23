
void FUN_08001d20(int param_1)

{
  undefined *puVar1;
  uint *puVar2;
  
  puVar1 = DAT_08001d94;
  if (param_1 != 7) {
    *DAT_08001d94 = (char)param_1;
  }
  puVar2 = DAT_08001d98;
  switch(*puVar1) {
  case 0:
    FUN_08001d9c();
    break;
  case 1:
    FUN_08001d9c();
    goto LAB_08001d62;
  case 2:
    puVar1[1] = 2;
    *puVar1 = 3;
    return;
  case 3:
    puVar1[1] = puVar1[1] + -1;
    if (puVar1[1] != '\0') {
      return;
    }
LAB_08001d62:
    *puVar1 = 4;
    return;
  case 4:
    *DAT_08001d98 = *DAT_08001d98 & 0xffff | 0x10;
    *puVar1 = 5;
    puVar1[1] = 10;
    return;
  case 5:
    puVar1[1] = puVar1[1] + -1;
    if (puVar1[1] != '\0') {
      return;
    }
    *puVar2 = *puVar2 & 0xffef;
  }
  *puVar1 = 6;
  return;
}

