
void app_vector_56(void)

{
  int iVar1;
  
  iVar1 = FUN_08006434(0x2000);
  if (iVar1 != 0) {
    FUN_08006428(0x2000);
  }
  iVar1 = FUN_08006434(0x4000);
  if (iVar1 != 0) {
    FUN_08006428(0x4000);
  }
  iVar1 = FUN_08006434(0x8000);
  if (iVar1 != 0) {
    FUN_08006428(0x8000);
    return;
  }
  return;
}

