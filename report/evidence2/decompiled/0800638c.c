
void app_vector_26(void)

{
  int iVar1;
  int iVar2;
  
  iVar1 = FUN_08006434(0x10);
  if (iVar1 == 0) {
    return;
  }
  iVar2 = FUN_08006696(DAT_080063e0,0x20);
  iVar1 = DAT_080063e4;
  if (iVar2 == 0) {
    *(short *)(DAT_080063e4 + 10) = *(short *)(DAT_080063e4 + 10) + 1;
  }
  else {
    *(short *)(DAT_080063e4 + 8) = *(short *)(DAT_080063e4 + 8) + 1;
  }
  *DAT_080063e8 = 0;
  *DAT_080063ec = 0;
  *(undefined *)(iVar1 + 2) = 1;
  *(undefined *)(iVar1 + 5) = 1;
  if (*DAT_080063f0 == '\0') {
    *DAT_080063f0 = '\b';
    *DAT_080063f4 = 0;
  }
  FUN_08006428(0x10);
  return;
}

