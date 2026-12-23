
void boot_vector_39(void)

{
  int iVar1;
  
  iVar1 = FUN_080010e4(0x20);
  if (iVar1 != 0) {
    if (2 < *DAT_080010d0) {
      *DAT_080010d4 = 1;
    }
    *DAT_080010e0 = 0x20;
    return;
  }
  return;
}

