
void FUN_080098ec(uint param_1,uint param_2,uint param_3)

{
  int iVar1;
  undefined *puVar2;
  uint uVar3;
  uint uVar4;
  uint uVar5;
  
  uVar4 = 0;
  if (((param_1 != 1) && (param_1 != 2)) && (param_1 != 3)) {
    *DAT_080099f0 = 0;
    FUN_08009a4c(0x5a);
    FUN_08009a4c(0x5a);
    FUN_08009a4c(0x5a);
    FUN_08009a4c(0xee);
    FUN_08009a4c(0x51);
    FUN_08009a4c(1);
    FUN_08009a4c(3);
    FUN_08009a4c(param_1);
    FUN_08009a4c(param_2);
    FUN_08009a4c(param_3);
    iVar1 = DAT_080099f4;
    FUN_08009a4c(*(undefined *)(DAT_080099f4 + 5));
    FUN_08009a4c(8);
    puVar2 = DAT_080099f8;
    uVar5 = param_1 ^ 0x53 ^ param_2 ^ param_3 ^ (uint)*(byte *)(iVar1 + 5) ^ 8;
    uVar3 = 0;
    do {
      if (param_1 == 4) {
        uVar4 = (uint)*(byte *)(DAT_080099fc + param_2 * 0x128 + param_3 * 8 + uVar3);
      }
      else if (((param_1 != 1) && (param_1 != 2)) && ((param_1 != 3 && (param_1 == 9)))) {
        uVar4 = (uint)(byte)puVar2[uVar3 + param_3 * 8];
        if (((param_3 == 1) && (puVar2[0xe] == '\0')) && (uVar3 == 0)) {
          uVar4 = 0;
        }
        if (param_3 == 0) {
          *DAT_08009a00 = *puVar2;
        }
      }
      uVar5 = uVar5 ^ uVar4;
      FUN_08009a4c(uVar4);
      uVar3 = uVar3 + 1 & 0xff;
    } while (uVar3 < 8);
    FUN_08009a4c(param_2);
    FUN_08009a4c(param_3);
    FUN_08009a4c(uVar5 ^ param_2 ^ param_3);
    FUN_08009a4c(0xaa);
    return;
  }
  return;
}

