
void FUN_080025dc(void)

{
  uint *puVar1;
  
  puVar1 = DAT_0800261c;
  *DAT_0800261c = *DAT_0800261c | 1;
  puVar1[1] = puVar1[1] & DAT_08002620;
  *puVar1 = *puVar1 & DAT_08002624;
  *puVar1 = *puVar1 & 0xfffbffff;
  puVar1[1] = puVar1[1] & 0xff80ffff;
  puVar1[2] = 0x9f0000;
  FUN_08001fe8();
  *DAT_08002628 = 0x8000000;
  return;
}

