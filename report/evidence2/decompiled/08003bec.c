
/* WARNING: Globals starting with '_' overlap smaller symbols at the same address */

void FUN_08003bec(void)

{
  ushort uVar1;
  int iVar2;
  ushort *puVar3;
  char *pcVar4;
  char *pcVar5;
  undefined *puVar6;
  undefined2 *puVar7;
  char *pcVar8;
  
  FUN_080017c8(0x8000000,0);
  FUN_080017dc();
  iVar2 = _DAT_08003d14;
  *(undefined *)(_DAT_08003d14 + 1) = 0;
  FUN_080017b4(0x500);
  FUN_08001af0(0x3d,1);
  FUN_08001af0(0x4000);
  FUN_08001ad8(0x20000);
  FUN_08002a3c();
  enableIRQinterrupts();
  FUN_080029f8(0x43);
  FUN_080029f8(0x11);
  FUN_08000e5e(10);
  FUN_080029f8(0x43);
  FUN_080029f8(0x11);
  FUN_08000e5e(10);
  FUN_080029f8(0x43);
  FUN_080029f8(0x11);
  FUN_08000e5e(10);
  disableIRQinterrupts();
  if (((*(char *)(iVar2 + 1) == '\0') && (*(int *)(iVar2 + 8) == 1)) && (*(int *)(iVar2 + 0xc) == 0)
     ) {
    FUN_08001410();
  }
  FUN_08002090();
  enableIRQinterrupts();
  if (*(int *)(iVar2 + 0xc) == 1) {
    *(undefined4 *)(iVar2 + 0xc) = 0;
    FUN_080021d4(DAT_08003d44 + -4,DAT_08003d44,*(undefined4 *)(iVar2 + 0xc));
    FUN_080016f6(0x80,s_Product_Updates_08003d48);
    pcVar8 = s_Don_t_turn_off_08003d5c;
  }
  else {
    FUN_080016f6(0x80,s__________________08003d17 + 1);
    pcVar8 = s__________________08003d17 + 1;
  }
  FUN_080016f6(0xc0,pcVar8);
  pcVar5 = DAT_08003d38;
  pcVar4 = DAT_08003d34;
  puVar3 = DAT_08003d30;
  pcVar8 = DAT_08003d2c;
  do {
    while( true ) {
      do {
        FUN_080027a4();
      } while (*pcVar8 != '\x01');
      *pcVar8 = '\0';
      uVar1 = *puVar3;
      *puVar3 = uVar1 + 1;
      puVar6 = DAT_08003d3c;
      if ((ushort)(uVar1 + 1) < 0x65) break;
      *puVar3 = 0;
      *pcVar4 = '\0';
      *puVar6 = 0;
      *DAT_08003d40 = 0;
LAB_08003ce0:
      if (*pcVar5 != '\0') {
        *pcVar5 = '\0';
        FUN_080015a8();
      }
    }
    if (*pcVar4 != '\x01') goto LAB_08003ce0;
    if (*pcVar5 != '\x01') {
      *pcVar5 = '\x01';
      FUN_0800090c();
    }
    *DAT_08003d70 = 0;
    puVar7 = DAT_08003d74;
    *(undefined2 *)(iVar2 + 4) = 0;
    *(undefined2 *)(iVar2 + 2) = 0;
    *puVar7 = 0;
  } while( true );
}

