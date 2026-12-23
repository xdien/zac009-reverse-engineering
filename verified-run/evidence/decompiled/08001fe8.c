
void FUN_08001fe8(void)

{
  uint *puVar1;
  uint *puVar2;
  int local_8;
  
  puVar1 = DAT_08002088;
  local_8 = 0;
  *DAT_08002088 = *DAT_08002088 | 0x10000;
  puVar2 = DAT_0800208c;
  do {
    local_8 = local_8 + 1;
    if ((*puVar1 & 0x20000) != 0) break;
  } while (local_8 != 0x500);
  if ((int)(*puVar1 << 0xe) < 0) {
    *DAT_0800208c = *DAT_0800208c | 0x10;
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
    return;
  }
  return;
}

