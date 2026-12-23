
void FUN_08009a90(undefined4 param_1)

{
  undefined4 uVar1;
  short sVar2;
  int iVar3;
  ushort uVar4;
  
  uVar1 = DAT_08009ab4;
  FUN_08009e64(DAT_08009ab4,param_1);
  do {
    iVar3 = FUN_08009d1c(uVar1,0x40);
  } while (iVar3 == 0);
  for (sVar2 = 100; sVar2 != 0; sVar2 = sVar2 + -1) {
    uVar4 = 0;
    do {
      uVar4 = uVar4 + 1;
    } while (uVar4 < 10);
  }
  return;
}

