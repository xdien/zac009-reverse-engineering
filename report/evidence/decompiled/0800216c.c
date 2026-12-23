
undefined4 FUN_0800216c(undefined4 param_1,undefined4 param_2,undefined4 param_3,undefined4 param_4)

{
  int *piVar1;
  undefined2 uVar2;
  undefined *puVar3;
  int iVar4;
  undefined4 unaff_r4;
  undefined *puVar5;
  undefined4 in_lr;
  
  piVar1 = DAT_080021d0;
  puVar5 = (undefined *)
           (DAT_080021cc +
           (uint)*(ushort *)(((uint)(*DAT_080021c8 << 0x10) >> 0xf) + DAT_080021cc + 8) * 2);
  puVar3 = (undefined *)*DAT_080021d0;
  if (puVar3[8] != '\t') {
    *puVar3 = *puVar5;
    puVar3[1] = puVar5[1];
    uVar2 = FUN_080006e2(*(undefined2 *)(puVar5 + 4));
    *(undefined2 *)(*piVar1 + 2) = uVar2;
    uVar2 = FUN_080006e2(*(undefined2 *)(puVar5 + 8));
    iVar4 = *piVar1;
    *(undefined2 *)(iVar4 + 4) = uVar2;
    *(undefined2 *)(iVar4 + 6) = *(undefined2 *)(puVar5 + 0xc);
  }
  iVar4 = *piVar1;
  *(undefined *)(iVar4 + 8) = 1;
  if (*(short *)(iVar4 + 6) == 0) {
    FUN_080018fc();
  }
  else {
    FUN_08000cb4();
  }
  FUN_08001ea8(0,*(undefined *)(DAT_08001a70 + 0x2c),param_3,param_4,unaff_r4,in_lr);
  if (*(char *)(*DAT_08001a74 + 8) == '\b') {
    *DAT_08001a78 = 0x1000;
    *DAT_08001a7c = 0x10;
  }
  else if (*(char *)(*DAT_08001a74 + 8) == '\t') {
    return 1;
  }
  return 0;
}

