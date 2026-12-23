
void FUN_08006bc4(void)

{
  int iVar1;
  undefined *puVar2;
  int iVar3;
  int iVar4;
  uint uVar5;
  undefined *puVar6;
  bool bVar7;
  undefined4 local_28;
  
  local_28 = 0;
  FUN_08006a10(1,&local_28);
  puVar2 = DAT_08006f74;
  iVar1 = DAT_08006f70;
  puVar6 = (undefined *)(DAT_08006f70 + -0x28);
  bVar7 = (char)local_28 == -0x46;
  do {
    do {
      if (bVar7) goto LAB_08006e04;
      FUN_08006a10(2,&local_28,1);
      bVar7 = (char)local_28 == -0x45;
    } while (bVar7);
    FUN_08006a10(3,&local_28,1);
    bVar7 = (char)local_28 == -0x44;
  } while (bVar7);
  uVar5 = 0;
  do {
    FUN_08006b48(uVar5 * 0x10 + 0x80,DAT_08006f78,0x10);
    *(undefined2 *)(iVar1 + -0x14) = 0xffff;
    FUN_080073f8(2,uVar5);
    uVar5 = uVar5 + 1 & 0xff;
  } while (uVar5 < 7);
  *puVar2 = 4;
  puVar2[1] = 0;
  *(undefined2 *)(puVar2 + 8) = 0x3c;
  puVar2[10] = 0x19;
  puVar2[0xb] = 0;
  puVar2[0xc] = 0;
  puVar2[0xd] = 0x32;
  puVar2[0xe] = 1;
  puVar2[3] = 0;
  puVar2[0x10] = 6;
  puVar2[0x11] = 0xc;
  puVar2[0x12] = 0xf;
  puVar2[0x13] = 0x12;
  puVar2[0x14] = 0x16;
  puVar2[0x15] = 0x17;
  puVar2[0x16] = 0;
  puVar2[0x17] = 0;
  FUN_08006b48(0x390,DAT_08006f74,0x18);
  *puVar6 = 1;
  FUN_08006b48(0x11,DAT_08006f70 + -0x28,1);
  *(undefined *)(iVar1 + -0x27) = 0;
  FUN_08006b48(0x12,DAT_08006f70 + -0x27,1);
  *(undefined *)(iVar1 + -0x26) = 0;
  FUN_08006b48(0x13,DAT_08006f70 + -0x26,1);
  *(undefined *)(iVar1 + -0x25) = 1;
  FUN_08006b48(0x14,DAT_08006f70 + -0x25,1);
  *(undefined *)(iVar1 + -0x24) = 0x19;
  FUN_08006b48(0x16,DAT_08006f70 + -0x24,1);
  *(undefined *)(iVar1 + -0x23) = 0;
  FUN_08006b48(0x17,DAT_08006f70 + -0x23,1);
  *(undefined *)(iVar1 + -0x22) = 0;
  FUN_08006b48(0x18,DAT_08006f70 + -0x22,1);
  *(undefined *)(iVar1 + -0x1d) = 0;
  FUN_08006b48(0x10,DAT_08006f70 + -0x1d,1);
  uVar5 = 0;
  do {
    FUN_08006b48(uVar5 * 0x14 + 0x40,uVar5 * 0x15 + iVar1,0x14);
    uVar5 = uVar5 + 1 & 0xff;
  } while (uVar5 < 2);
  *(undefined *)(iVar1 + -0x21) = 1;
  FUN_08006b48(800,DAT_08006f70 + -0x21,1);
  *(undefined *)(iVar1 + -0x20) = 0x14;
  FUN_08006b48(0x321,DAT_08006f70 + -0x20,1);
  *(undefined *)(iVar1 + -0x1f) = 0x15;
  FUN_08006b48(0x322,DAT_08006f70 + -0x1f,1);
  *(undefined *)(iVar1 + -0x1e) = 0x16;
  FUN_08006b48(0x323,DAT_08006f70 + -0x1e,1);
  *(undefined *)(iVar1 + -0x1c) = 0;
  FUN_08006b48(0x328,DAT_08006f70 + -0x1c,1);
  *(undefined2 *)(iVar1 + -0x1a) = 0;
  FUN_08006b48(0x324,DAT_08006f70 + -0x1a,2);
  *(undefined2 *)(iVar1 + -0x18) = 0;
  FUN_08006b48(0x326,DAT_08006f70 + -0x18,2);
  *(undefined2 *)(iVar1 + -0x16) = 0;
  FUN_08006b48(0x353,DAT_08006f70 + -0x16,2);
  FUN_08006b48(0x334,DAT_08006f70 + -0xe,6);
  FUN_08006b48(0x355,DAT_08006f78 + 0x40,0x32);
  local_28 = 0xba;
  FUN_08006b48(1,&local_28);
  local_28 = 0xbb;
  FUN_08006b48(2,&local_28,1);
  local_28 = 0xbc;
  FUN_08006b48(3,&local_28,1);
LAB_08006e04:
  FUN_0800614e(10);
  FUN_08006a10(0x355,DAT_08006f74 + -0x32,0x32);
  FUN_0800614e(10);
  puVar6 = DAT_08006f74;
  uVar5 = 0;
  do {
    FUN_08006a10(uVar5 * 0x10 + 0x80,puVar6 + uVar5 * 0x10 + -0xa2,0xf);
    uVar5 = uVar5 + 1 & 0xff;
  } while (uVar5 < 7);
  FUN_0800614e(10);
  *(undefined2 *)(iVar1 + -0x12) = 0xffff;
  FUN_080073f8(1,0);
  uVar5 = 0;
  do {
    FUN_08006a10(uVar5 * 0x14 + 0x40,uVar5 * 0x15 + iVar1,0x14);
    uVar5 = uVar5 + 1 & 0xff;
  } while (uVar5 < 2);
  FUN_08006a10(0x390,DAT_08006f74,0x18);
  iVar4 = FUN_08006696(DAT_08006f7c,0x8000);
  if (iVar4 == 0) {
    puVar2[2] = 1;
  }
  else {
    puVar2[2] = 1;
  }
  FUN_08006a10(0x11,DAT_08006f70 + -0x28,1);
  FUN_08006a10(0x19,DAT_08006f70 + -8,6);
  FUN_08006a10(0x16,DAT_08006f70 + -0x24,1);
  FUN_08006a10(0x17,DAT_08006f70 + -0x23,1);
  FUN_08006a10(0x18,DAT_08006f70 + -0x22,1);
  FUN_08006a10(0x3b0,DAT_08006f80,1);
  FUN_08006a10(0x12,DAT_08006f70 + -0x27,1);
  FUN_08006a10(0x13,DAT_08006f70 + -0x26,1);
  FUN_08006a10(0x14,DAT_08006f70 + -0x25,1);
  FUN_08006a10(0x10,DAT_08006f70 + -0x1d,1);
  FUN_08006a10(800,DAT_08006f70 + -0x21,1);
  FUN_08006a10(0x321,DAT_08006f70 + -0x20,1);
  FUN_08006a10(0x322,DAT_08006f70 + -0x1f,1);
  FUN_08006a10(0x323,DAT_08006f70 + -0x1e,1);
  iVar3 = DAT_08006f88;
  iVar4 = DAT_08006f84;
  uVar5 = 0;
  do {
    *(undefined4 *)(iVar3 + uVar5 * 4) = *(undefined4 *)(iVar4 + uVar5 * 4 + 0x800);
    uVar5 = uVar5 + 1 & 0xff;
  } while (uVar5 < 8);
  puVar2[0xe] = 1;
  if (0xf9 < *(byte *)(iVar1 + -0x25) - 1) {
    *(undefined *)(iVar1 + -0x25) = 1;
  }
  return;
}

