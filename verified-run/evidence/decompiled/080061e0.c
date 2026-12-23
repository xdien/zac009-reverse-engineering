
void app_vector_22(void)

{
  int iVar1;
  int iVar2;
  
  iVar1 = FUN_08006434(1);
  if (iVar1 == 0) {
    return;
  }
  iVar2 = FUN_08006696(DAT_08006234,2);
  iVar1 = DAT_08006238;
  if (iVar2 == 0) {
    *(short *)(DAT_08006238 + 8) = *(short *)(DAT_08006238 + 8) + 1;
  }
  else {
    *(short *)(DAT_08006238 + 10) = *(short *)(DAT_08006238 + 10) + 1;
  }
  *DAT_0800623c = 0;
  *DAT_08006240 = 0;
  *(undefined *)(iVar1 + 2) = 1;
  *(undefined *)(iVar1 + 3) = 1;
  if (*DAT_08006244 == '\0') {
    *DAT_08006244 = '\b';
    *DAT_08006248 = 0;
  }
  FUN_08006428(1);
  return;
}

