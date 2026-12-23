
void boot_vector_23(void)

{
  bool bVar1;
  bool bVar2;
  char *pcVar3;
  undefined4 uVar4;
  int iVar5;
  uint uVar6;
  
  uVar4 = DAT_08000fc8;
  pcVar3 = DAT_08000fc4;
  bVar1 = false;
  bVar2 = false;
  pcVar3[8] = '\0';
  pcVar3[9] = '\0';
  pcVar3[10] = '\0';
  pcVar3[0xb] = '\0';
  do {
    iVar5 = FUN_08001318(uVar4,2);
    if (iVar5 != 0) {
      uVar6 = FUN_08001aac();
      if (0xf9 < uVar6) goto LAB_08000fb8;
      if (uVar6 - 200 < 0x32) {
        bVar1 = true;
      }
      else {
        if (uVar6 - 0x55 < 0x73) {
          pcVar3[1] = '\x01';
          *pcVar3 = *pcVar3 + '\x01';
LAB_08000fb8:
          *DAT_080010e0 = 2;
          return;
        }
        if (uVar6 - 0x32 < 0x23) {
          bVar2 = true;
        }
        else if (uVar6 - 10 < 0x28) {
          bVar2 = false;
        }
        if (!bVar1) goto LAB_08000faa;
      }
      uVar6 = *(uint *)(pcVar3 + 4);
      *(uint *)(pcVar3 + 4) = uVar6 >> 1;
      if (bVar2) {
        *(uint *)(pcVar3 + 4) = (uVar6 >> 1) + 0x80000000;
      }
      *pcVar3 = '\0';
    }
LAB_08000faa:
    if (DAT_08000fcc < *(uint *)(pcVar3 + 8)) goto LAB_08000fb8;
    *(uint *)(pcVar3 + 8) = *(uint *)(pcVar3 + 8) + 1;
  } while( true );
}

