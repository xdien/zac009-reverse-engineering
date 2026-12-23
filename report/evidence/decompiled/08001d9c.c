
void FUN_08001d9c(void)

{
  uint *puVar1;
  
  puVar1 = DAT_08001db8;
  *DAT_08001db8 = *DAT_08001db8 & 0xfffb;
  FUN_0800172c();
  *puVar1 = 0xbf00;
  return;
}

