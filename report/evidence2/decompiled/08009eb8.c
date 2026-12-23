
void FUN_08009eb8(void)

{
  int iVar1;
  int *piVar2;
  undefined4 *puVar3;
  
  piVar2 = DAT_08009ed4;
  iVar1 = DAT_08009ed0;
  *DAT_08009ed4 = DAT_08009ed0;
  *(undefined *)(iVar1 + 8) = 2;
  puVar3 = DAT_08009ed8;
  piVar2[1] = (int)DAT_08009ed8;
  piVar2[2] = DAT_08009edc;
                    /* WARNING: Could not recover jumptable at 0x08009ecc. Too many branches */
                    /* WARNING: Treating indirect jump as call */
  (*(code *)*puVar3)();
  return;
}

