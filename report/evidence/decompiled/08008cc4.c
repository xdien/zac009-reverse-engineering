
void FUN_08008cc4(void)

{
  ushort uVar1;
  undefined4 uVar2;
  undefined4 uVar3;
  undefined4 uVar4;
  ushort *puVar5;
  char *pcVar6;
  undefined4 in_r3;
  undefined4 local_28;
  
  local_28 = in_r3;
  FUN_08007a30(0x500);
  FUN_08007ca4(0x3d,1);
  FUN_08007ca4(0x4000,1);
  FUN_08007c88(0x20000);
  FUN_08007c88(0x40000);
  FUN_08007c88(1);
  FUN_08006634(DAT_08008fa8,1);
  uVar2 = DAT_08008fac;
  local_28 = 0x10020014;
  FUN_0800658c(DAT_08008fac,&local_28);
  FUN_080066a4(uVar2,0x10);
  FUN_080066a4(uVar2,4);
  uVar3 = DAT_08008fb0;
  local_28 = 0x10024000;
  FUN_0800658c(DAT_08008fb0,&local_28);
  FUN_080066a4(uVar3,0x4000);
  uVar4 = DAT_08008fb4;
  local_28 = 0x10020100;
  FUN_0800658c(DAT_08008fb4,&local_28);
  FUN_080066a4(uVar4,0x100);
  local_28 = 0x10020060;
  FUN_0800658c(uVar4,&local_28);
  local_28 = CONCAT22(local_28._2_2_,0x400);
  FUN_0800658c(uVar2,&local_28);
  FUN_080066a4(uVar2,0x400);
  FUN_080066a4(uVar4,0x20);
  FUN_080066a4(uVar4,0x40);
  FUN_0800614e(100);
  FUN_080066a8(uVar4,0x20);
  FUN_0800614e(100);
  FUN_080066a8(uVar2,0x400);
  FUN_0800614e(100);
  FUN_0800614e(100);
  local_28 = 0x10020200;
  FUN_0800658c(uVar2,&local_28);
  local_28 = 0x10028000;
  FUN_0800658c(uVar3,&local_28);
  FUN_080066a4(uVar3,0x8000);
  local_28 = 0x28020100;
  FUN_0800658c(uVar2,&local_28);
  local_28 = 0x10020020;
  FUN_0800658c(uVar2,&local_28);
  FUN_080066a4(uVar2,0x20);
  local_28 = 0x28020002;
  FUN_0800658c(uVar2,&local_28);
  FUN_080064d4();
  FUN_08009744();
  FUN_080094cc();
  FUN_0800683c();
  FUN_08006780();
  FUN_08009ab8();
  FUN_08006460();
  FUN_080066a8(uVar2,0x10);
  FUN_08006bc4();
  FUN_0800614e(0x32);
  puVar5 = DAT_08008fb8;
  do {
    *puVar5 = 0;
    pcVar6 = DAT_08008fbc;
    *DAT_08008fbc = '\0';
    while( true ) {
      FUN_080098ec(4,0,0x1f);
      FUN_0800614e(10);
      if (0xdac < *puVar5) break;
      if (*pcVar6 != '\0') {
        FUN_0800614e(200);
        FUN_0800614e(10);
        FUN_080066a8(uVar3,0x8000);
        FUN_0800a0c0(*DAT_08008fd0);
        thunk_FUN_080089e0();
        FUN_080066a8(DAT_08008fb4,0x40);
        *DAT_08008fd4 = 1;
        FUN_0800614e(100);
        *DAT_08008fd8 = 1;
        FUN_08006f8c();
        *DAT_08008fdc = 4;
        *DAT_08008fe0 = 0;
        *DAT_08008fe4 = 0x1f;
        FUN_08009e88();
        FUN_08009a70(0x66);
        FUN_08009a70(0x66);
        FUN_08009a70(0x66);
        FUN_08009a70(*DAT_08008fe8);
        FUN_08009a70(0);
        FUN_08009a70(0xe6);
        *DAT_08008fec = 0;
        *DAT_08008ff0 = 0;
        FUN_0800614e(100);
        FUN_080066a8(uVar2,0x20);
        return;
      }
    }
    *puVar5 = 0;
    FUN_080066a4(uVar3,0x4000);
    FUN_0800614e(300);
    FUN_080066a8(uVar3,0x4000);
    FUN_080066a4(uVar2,0x10);
    FUN_0800614e(300);
    FUN_080066a8(uVar2,0x10);
    uVar1 = puVar5[1];
    puVar5[1] = uVar1 + 1;
  } while ((ushort)(uVar1 + 1) < 5);
  *DAT_08008fc0 = 1;
  FUN_0800907c(DAT_08008fc4 + -4,DAT_08008fc4,1);
  *DAT_08008fc8 = *DAT_08008fc8 & 0x700 | DAT_08008fcc;
  DataSynchronizationBarrier(0);
  do {
                    /* WARNING: Do nothing block with infinite loop */
  } while( true );
}

