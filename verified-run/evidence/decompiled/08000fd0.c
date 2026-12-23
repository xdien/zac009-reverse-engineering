
void boot_vector_24(void)

{
  int iVar1;
  int iVar2;
  
  iVar1 = FUN_080010e4(4);
  if (iVar1 == 0) {
    return;
  }
  iVar2 = FUN_08001318(DAT_08001024,8);
  iVar1 = DAT_08001028;
  if (iVar2 == 0) {
    *(short *)(DAT_08001028 + 8) = *(short *)(DAT_08001028 + 8) + 1;
  }
  else {
    *(short *)(DAT_08001028 + 6) = *(short *)(DAT_08001028 + 6) + 1;
  }
  *DAT_0800102c = 0;
  *DAT_08001030 = 0;
  *(undefined *)(iVar1 + 2) = 1;
  *(undefined *)(iVar1 + 4) = 1;
  if (*DAT_08001034 == '\0') {
    *DAT_08001034 = '\b';
    *DAT_08001038 = 0;
  }
  *DAT_080010e0 = 4;
  return;
}

