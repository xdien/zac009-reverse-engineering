
void thunk_FUN_08008c14(void)

{
  uint *puVar1;
  uint *puVar2;
  int iStack_8;
  
  puVar1 = DAT_08008cbc;
  iStack_8 = 0;
  *DAT_08008cbc = *DAT_08008cbc | 0x10000;
  puVar2 = DAT_08008cc0;
  do {
    iStack_8 = iStack_8 + 1;
    if ((*puVar1 & 0x20000) != 0) break;
  } while (iStack_8 != 0x500);
  if ((int)(*puVar1 << 0xe) < 0) {
    *DAT_08008cc0 = *DAT_08008cc0 | 0x10;
    *puVar2 = *puVar2 & 0xfffffffc;
    *puVar2 = *puVar2 | 2;
    puVar1[1] = puVar1[1];
    puVar1[1] = puVar1[1];
    puVar1[1] = puVar1[1] | 0x400;
    puVar1[1] = puVar1[1] & 0xffc0ffff;
    puVar1[1] = puVar1[1] | 0x1d0000;
    *puVar1 = *puVar1 | 0x1000000;
    do {
    } while (-1 < (int)(*puVar1 << 6));
    puVar1[1] = puVar1[1] & 0xfffffffc;
    puVar1[1] = puVar1[1] | 2;
    do {
    } while ((puVar1[1] << 0x1c) >> 0x1e != 2);
  }
  return;
}

