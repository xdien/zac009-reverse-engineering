
undefined4 FUN_08009008(void)

{
  char cVar1;
  int *piVar2;
  undefined2 uVar3;
  undefined *puVar4;
  int iVar5;
  undefined *puVar6;
  
  piVar2 = DAT_08009078;
  puVar6 = (undefined *)
           (DAT_08009074 + (uint)*(ushort *)(((*DAT_08009070 & 0xffff) + 4) * 2 + DAT_08009074) * 2)
  ;
  puVar4 = (undefined *)*DAT_08009078;
  if (puVar4[8] != '\t') {
    *puVar4 = *puVar6;
    puVar4[1] = puVar6[1];
    uVar3 = FUN_0800596e(*(undefined2 *)(puVar6 + 4));
    *(undefined2 *)(*piVar2 + 2) = uVar3;
    uVar3 = FUN_0800596e(*(undefined2 *)(puVar6 + 8));
    iVar5 = *piVar2;
    *(undefined2 *)(iVar5 + 4) = uVar3;
    *(undefined2 *)(iVar5 + 6) = *(undefined2 *)(puVar6 + 0xc);
  }
  iVar5 = *piVar2;
  *(undefined *)(iVar5 + 8) = 1;
  if (*(short *)(iVar5 + 6) == 0) {
    FUN_08007a74();
  }
  else {
    FUN_08005f94();
  }
  FUN_08008ac8(0,*(undefined *)(DAT_08007bf8 + 0x2c));
  cVar1 = *(char *)(*DAT_08007bfc + 8);
  if (cVar1 == '\b') {
    *DAT_08007c00 = 0x1000;
    *DAT_08007c04 = 0x10;
  }
  if (cVar1 != '\t') {
    return 0;
  }
  return 1;
}

