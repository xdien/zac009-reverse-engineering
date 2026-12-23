
undefined4 FUN_08000848(void)

{
  byte bVar1;
  uint uVar2;
  
  bVar1 = *(byte *)(DAT_08000898 + 0xb) ^
          *(byte *)(DAT_08000898 + 10) ^
          *(byte *)(DAT_08000898 + 9) ^
          *(byte *)(DAT_08000898 + 8) ^
          *(byte *)(DAT_08000898 + 7) ^
          *(byte *)(DAT_08000898 + 6) ^ *(byte *)(DAT_08000898 + 5) ^ *(byte *)(DAT_08000898 + 4) ^
          *(byte *)(DAT_08000898 + 0xc) ^ *(byte *)(DAT_08000898 + 0xd);
  for (uVar2 = 0; uVar2 < *(ushort *)(DAT_08000898 + 0xc); uVar2 = uVar2 + 1 & 0xffff) {
    bVar1 = bVar1 ^ *(byte *)(DAT_08000898 + uVar2 + 0xe);
  }
  if (*(byte *)(DAT_08000898 + 0xd6) == bVar1) {
    return 1;
  }
  return 0;
}

