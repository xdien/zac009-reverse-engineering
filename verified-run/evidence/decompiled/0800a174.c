
void FUN_0800a174(undefined2 *param_1,int param_2,int param_3)

{
  undefined2 uVar1;
  undefined2 *puVar2;
  uint uVar3;
  
  puVar2 = (undefined2 *)(DAT_0800a19c + param_2 * 2);
  for (uVar3 = param_3 + 1U >> 1; uVar3 != 0; uVar3 = uVar3 - 1) {
    uVar1 = *param_1;
    param_1 = param_1 + 1;
    *puVar2 = uVar1;
    puVar2 = puVar2 + 2;
  }
  return;
}

