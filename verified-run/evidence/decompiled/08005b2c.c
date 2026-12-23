
undefined4 FUN_08005b2c(void)

{
  uint uVar1;
  byte bVar2;
  
  bVar2 = *(byte *)(DAT_08005b7c + 0xb) ^
          *(byte *)(DAT_08005b7c + 10) ^
          *(byte *)(DAT_08005b7c + 9) ^
          *(byte *)(DAT_08005b7c + 8) ^
          *(byte *)(DAT_08005b7c + 7) ^
          *(byte *)(DAT_08005b7c + 6) ^ *(byte *)(DAT_08005b7c + 5) ^ *(byte *)(DAT_08005b7c + 4) ^
          *(byte *)(DAT_08005b7c + 0xc) ^ *(byte *)(DAT_08005b7c + 0xd);
  for (uVar1 = 0; uVar1 < *(ushort *)(DAT_08005b7c + 0xc); uVar1 = uVar1 + 1 & 0xffff) {
    bVar2 = bVar2 ^ *(byte *)(DAT_08005b7c + uVar1 + 0xe);
  }
  if (*(byte *)(DAT_08005b7c + 0x19e) == bVar2) {
    return 1;
  }
  return 0;
}

