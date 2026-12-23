
void boot_vector_26(void)

{
  int iVar1;
  int iVar2;
  
  iVar1 = FUN_080010e4(0x10);
  if (iVar1 == 0) {
    return;
  }
  iVar2 = FUN_08001318(DAT_08001090,0x20);
  iVar1 = DAT_08001094;
  if (iVar2 == 0) {
    *(short *)(DAT_08001094 + 8) = *(short *)(DAT_08001094 + 8) + 1;
  }
  else {
    *(short *)(DAT_08001094 + 6) = *(short *)(DAT_08001094 + 6) + 1;
  }
  *DAT_08001098 = 0;
  *DAT_0800109c = 0;
  *(undefined *)(iVar1 + 2) = 1;
  *(undefined *)(iVar1 + 5) = 1;
  if (*DAT_080010a0 == '\0') {
    *DAT_080010a0 = '\b';
    *DAT_080010a4 = 0;
  }
  *DAT_080010e0 = 0x10;
  return;
}

