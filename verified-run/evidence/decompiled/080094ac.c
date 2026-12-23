
void FUN_080094ac(void)

{
  uint *puVar1;
  
  puVar1 = DAT_080094c8;
  *DAT_080094c8 = *DAT_080094c8 & 0xffff | 8;
  *puVar1 = *puVar1 & 0xffff | 4;
  *DAT_0800645c = 3;
  return;
}

