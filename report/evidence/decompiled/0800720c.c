
uint FUN_0800720c(void)

{
  undefined2 uVar1;
  int iVar2;
  undefined4 uVar3;
  uint uVar4;
  
  iVar2 = DAT_08007248;
  *(undefined2 *)(DAT_08007248 + 0x1c) = 0;
  uVar3 = DAT_0800724c;
  uVar4 = FUN_08006690(DAT_0800724c);
  *(short *)(iVar2 + 0x1e) = (short)uVar4;
  if (uVar4 >> 0xe != 3) {
    FUN_0800617e();
    uVar4 = FUN_08006690(uVar3);
    *(short *)(iVar2 + 0x1e) = (short)uVar4;
    if (uVar4 >> 0xe != 3) {
      uVar1 = (undefined2)(uVar4 & 0xc000);
      *(undefined2 *)(iVar2 + 0x1e) = uVar1;
      *(undefined2 *)(iVar2 + 0x1c) = uVar1;
      return uVar4 & 0xc000;
    }
  }
  return 0;
}

