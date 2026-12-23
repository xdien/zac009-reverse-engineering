
undefined4 FUN_080024e0(void)

{
  int iVar1;
  uint uVar2;
  int iVar3;
  int iVar4;
  
  iVar3 = *DAT_08002558;
  uVar2 = (uint)*(byte *)(iVar3 + 5);
  iVar1 = DAT_0800255c + (uVar2 & 0xffffff7f) * 4;
  if ((int)(uVar2 << 0x18) < 0) {
    iVar4 = ((uint)(*(int *)(iVar1 + 0xc00) << 0x1a) >> 0x1e) << 4;
  }
  else {
    iVar4 = ((uint)(*(int *)(iVar1 + 0xc00) << 0x12) >> 0x1e) << 0xc;
  }
  if (((((uVar2 & 0xffffff7f) < (uint)*DAT_08002560) && (*(short *)(iVar3 + 2) == 0)) &&
      (iVar4 != 0)) && (*(char *)(iVar3 + 10) != '\0')) {
    if ((int)(uVar2 << 0x18) < 0) {
      uVar2 = *(uint *)(iVar1 + 0xc00) & 0x8fbf ^ 0x10;
    }
    else {
      uVar2 = *(uint *)(iVar1 + 0xc00) & 0xbf8f ^ 0x1000;
    }
    *(uint *)(iVar1 + 0xc00) = uVar2 | 0x8080;
    (**(code **)(*DAT_08002564 + 0x18))();
    return 0;
  }
  return 2;
}

