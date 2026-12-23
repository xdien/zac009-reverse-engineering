
void FUN_08002d7c(void)

{
  int iVar1;
  int *piVar2;
  undefined4 *puVar3;
  
  piVar2 = DAT_08002d98;
  iVar1 = DAT_08002d94;
  *DAT_08002d98 = DAT_08002d94;
  *(undefined *)(iVar1 + 8) = 2;
  iVar1 = DAT_08002da0;
  puVar3 = DAT_08002d9c;
  piVar2[1] = (int)DAT_08002d9c;
  piVar2[2] = iVar1;
                    /* WARNING: Could not recover jumptable at 0x08002d90. Too many branches */
                    /* WARNING: Treating indirect jump as call */
  (*(code *)*puVar3)();
  return;
}

