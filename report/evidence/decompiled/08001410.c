
void FUN_08001410(void)

{
  uint *puVar1;
  int iVar2;
  byte bVar3;
  uint uVar4;
  
  bVar3 = 0;
  do {
    if (((bVar3 != 0x13) && (bVar3 != 0x14)) && (bVar3 != 0x2a)) {
      (&DAT_e000e180)[(uint)(int)(char)bVar3 >> 5] = 1 << ((int)(char)bVar3 & 0x1fU);
    }
    iVar2 = DAT_08001470;
    puVar1 = DAT_08001468;
    bVar3 = bVar3 + 1;
  } while (bVar3 < 0x2b);
  disableIRQinterrupts();
  if ((*DAT_08001468 & DAT_0800146c) == 0x20000000) {
    uVar4 = DAT_08001468[1];
    *(uint *)(DAT_08001470 + 0x18) = uVar4;
    *(uint *)(iVar2 + 0x14) = uVar4;
    FUN_08000112(*puVar1);
                    /* WARNING: Could not recover jumptable at 0x08001464. Too many branches */
                    /* WARNING: Treating indirect jump as call */
    (**(code **)(iVar2 + 0x14))();
    return;
  }
  return;
}

