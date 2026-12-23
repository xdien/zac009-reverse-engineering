
void FUN_08001a18(undefined2 *param_1,int param_2,int param_3)

{
  undefined2 *puVar1;
  uint uVar2;
  
  puVar1 = (undefined2 *)(DAT_08001a34 + param_2 * 2);
  for (uVar2 = param_3 + 1U >> 1; uVar2 != 0; uVar2 = uVar2 - 1) {
    *param_1 = *puVar1;
    puVar1 = puVar1 + 2;
    param_1 = param_1 + 1;
  }
  return;
}

