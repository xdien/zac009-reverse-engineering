
void FUN_080025b0(void)

{
  uint *puVar1;
  
  puVar1 = DAT_080025cc;
  *DAT_080025cc = *DAT_080025cc & 0xffff | 8;
  *puVar1 = *puVar1 & 0xffff | 4;
  *DAT_0800110c = 3;
  return;
}

