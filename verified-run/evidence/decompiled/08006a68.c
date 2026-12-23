
void FUN_08006a68(uint param_1)

{
  int iVar1;
  uint uVar2;
  undefined4 *puVar3;
  undefined4 *puVar4;
  undefined8 uVar5;
  
  puVar4 = DAT_08006aa0 + -1;
  iVar1 = 8;
  uVar2 = param_1;
  puVar3 = DAT_08006aa0;
  while (iVar1 != 0) {
    *puVar3 = 0x40;
    FUN_08006b54(param_1,iVar1 - 1U & 0xff);
    if ((int)(uVar2 << 0x18) < 0) {
      *puVar4 = 0x80;
    }
    else {
      *puVar3 = 0x80;
    }
    uVar2 = (uVar2 << 0x19) >> 0x18;
    FUN_08006b54();
    *puVar4 = 0x40;
    uVar5 = FUN_08006b54();
    param_1 = (uint)uVar5;
    iVar1 = (int)((ulonglong)uVar5 >> 0x20);
  }
  *puVar3 = 0x40;
  return;
}

