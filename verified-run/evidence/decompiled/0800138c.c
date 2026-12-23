
void FUN_0800138c(void)

{
  int iVar1;
  uint uVar2;
  undefined local_38 [16];
  undefined4 local_28;
  undefined4 local_24;
  undefined4 local_20;
  
  iVar1 = DAT_080013d0;
  local_28 = *DAT_080013cc;
  local_24 = DAT_080013cc[1];
  uVar2 = 0;
  local_20 = DAT_080013cc[2];
  do {
    local_38[uVar2] = *(undefined *)((int)&local_28 + uVar2);
    FUN_080032e0(iVar1 + uVar2 * 2,&LAB_080013d4);
    uVar2 = uVar2 + 1 & 0xff;
  } while (uVar2 < 0xc);
  *(undefined *)(iVar1 + 0x18) = 0;
  return;
}

