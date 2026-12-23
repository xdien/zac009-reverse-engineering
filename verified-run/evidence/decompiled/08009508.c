
void FUN_08009508(void)

{
  uint *puVar1;
  
  puVar1 = DAT_08009548;
  *DAT_08009548 = *DAT_08009548 | 1;
  puVar1[1] = puVar1[1] & DAT_0800954c;
  *puVar1 = *puVar1 & DAT_08009550;
  *puVar1 = *puVar1 & 0xfffbffff;
  puVar1[1] = puVar1[1] & 0xff80ffff;
  puVar1[2] = 0x9f0000;
  thunk_FUN_08008c14();
  *DAT_08009554 = 0x8000000;
  return;
}

