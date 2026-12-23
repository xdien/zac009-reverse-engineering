
void FUN_08007efc(void)

{
  uint *puVar1;
  
  puVar1 = DAT_08007f18;
  *DAT_08007f18 = *DAT_08007f18 & 0xfffb;
  FUN_08007350();
  *puVar1 = 0xbf00;
  return;
}

