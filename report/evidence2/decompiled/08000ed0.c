
void boot_vector_22(void)

{
  int iVar1;
  int iVar2;
  
  iVar1 = FUN_080010e4(1);
  if (iVar1 == 0) {
    return;
  }
  iVar2 = FUN_08001318(DAT_08000f24,2);
  iVar1 = DAT_08000f28;
  if (iVar2 == 0) {
    *(short *)(DAT_08000f28 + 6) = *(short *)(DAT_08000f28 + 6) + 1;
  }
  else {
    *(short *)(DAT_08000f28 + 8) = *(short *)(DAT_08000f28 + 8) + 1;
  }
  *DAT_08000f2c = 0;
  *DAT_08000f30 = 0;
  *(undefined *)(iVar1 + 2) = 1;
  *(undefined *)(iVar1 + 3) = 1;
  if (*DAT_08000f34 == '\0') {
    *DAT_08000f34 = '\b';
    *DAT_08000f38 = 0;
  }
  *DAT_080010e0 = 1;
  return;
}

