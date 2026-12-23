
void FUN_08001ba4(undefined4 param_1,int param_2,int param_3)

{
  undefined *puVar1;
  int iVar2;
  uint uVar3;
  int iVar4;
  int iVar5;
  
  iVar5 = DAT_08001c74;
  iVar4 = DAT_08001c70;
  iVar2 = DAT_08001c6c;
  if (param_2 != 9) {
    return;
  }
  if (param_3 == 0x14) goto LAB_08001c08;
  if (param_3 < 0x15) {
    if (param_3 == 4) {
      uVar3 = 0;
      do {
        iVar5 = iVar2 + uVar3;
        puVar1 = (undefined *)(iVar4 + uVar3);
        uVar3 = uVar3 + 1 & 0xffff;
        *(undefined *)(iVar5 + 0xe) = *puVar1;
      } while (uVar3 < 10);
    }
    else {
      if (param_3 < 5) {
        if (((param_3 == 0) || (param_3 == 1)) || ((param_3 == 2 || (param_3 == 3))))
        goto LAB_08001c08;
        goto LAB_08001c06;
      }
      if (param_3 == 0x10) {
        *(int *)(DAT_08001c68 + 0x14) = DAT_08001c74;
        uVar3 = 0;
        do {
          iVar4 = iVar2 + uVar3;
          puVar1 = (undefined *)(iVar5 + uVar3);
          uVar3 = uVar3 + 1 & 0xffff;
          *(undefined *)(iVar4 + 0xe) = *puVar1;
        } while (uVar3 < 0x14);
      }
      else {
        if (param_3 != 0x11) {
          if ((param_3 == 0x12) || (param_3 == 0x13)) goto LAB_08001c08;
          goto LAB_08001c06;
        }
        FUN_0800138c();
        iVar4 = DAT_08001c78;
        uVar3 = 0;
        do {
          iVar5 = iVar2 + uVar3;
          puVar1 = (undefined *)(iVar4 + uVar3);
          uVar3 = uVar3 + 1 & 0xffff;
          *(undefined *)(iVar5 + 0xe) = *puVar1;
        } while (uVar3 < 0x18);
      }
    }
LAB_08001c28:
    *(short *)(iVar2 + 0xc) = (short)uVar3;
  }
  else {
    if (param_3 == 0x25) goto LAB_08001c08;
    if (param_3 < 0x26) {
      if (((param_3 == 0x15) || (param_3 == 0x22)) || ((param_3 == 0x23 || (param_3 == 0x24))))
      goto LAB_08001c08;
    }
    else {
      if (((param_3 == 0x26) || (param_3 == 0x27)) || (param_3 == 0x34)) goto LAB_08001c08;
      if (param_3 == 0xcc) {
        if (*(char *)(DAT_08001c68 + 3) == '\x01') {
          return;
        }
        *(char *)(DAT_08001c6c + 0xe) = *(char *)(DAT_08001c68 + 3);
        uVar3 = 1;
        goto LAB_08001c28;
      }
    }
LAB_08001c06:
    *(undefined2 *)(DAT_08001c6c + 0xc) = 0;
  }
LAB_08001c08:
  *(undefined *)(iVar2 + 4) = 0x53;
  *(undefined2 *)(iVar2 + 0xc) = 0;
  FUN_0800282c();
  return;
}

