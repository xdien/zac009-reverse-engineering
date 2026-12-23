
void app_vector_24(void)

{
  int iVar1;
  int iVar2;
  
  iVar1 = FUN_08006434(4);
  if (iVar1 == 0) {
    return;
  }
  iVar2 = FUN_08006696(DAT_08006374,8);
  iVar1 = DAT_08006378;
  if (iVar2 == 0) {
    *(short *)(DAT_08006378 + 10) = *(short *)(DAT_08006378 + 10) + 1;
  }
  else {
    *(short *)(DAT_08006378 + 8) = *(short *)(DAT_08006378 + 8) + 1;
  }
  *DAT_0800637c = 0;
  *DAT_08006380 = 0;
  *(undefined *)(iVar1 + 2) = 1;
  *(undefined *)(iVar1 + 4) = 1;
  if (*DAT_08006384 == '\0') {
    *DAT_08006384 = '\b';
    *DAT_08006388 = 0;
  }
  FUN_08006428(4);
  return;
}

