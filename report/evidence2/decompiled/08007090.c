
void FUN_08007090(void)

{
  int iVar1;
  undefined2 *puVar2;
  undefined *puVar3;
  undefined2 *puVar4;
  undefined2 *puVar5;
  char *pcVar6;
  byte bVar7;
  uint uVar8;
  ushort uVar9;
  
  uVar8 = FUN_0800720c();
  iVar1 = DAT_080071e8;
  if (uVar8 == 0) {
    if (*(char *)(DAT_080071e8 + 0x12) == '\x01') {
      if (*(ushort *)(DAT_080071e8 + 0x1a) < 100) {
        *(undefined *)(DAT_080071e8 + 0x15) = 2;
        *(undefined *)(iVar1 + 0x13) = 1;
      }
      else {
        *(undefined *)(DAT_080071e8 + 0x15) = 0;
        *(undefined *)(iVar1 + 0x13) = 0;
      }
    }
    else {
      *(undefined *)(DAT_080071e8 + 0x15) = 0;
      *(undefined *)(iVar1 + 0x14) = 1;
      *(undefined *)(iVar1 + 0x13) = 0;
    }
    *(undefined *)(iVar1 + 0x12) = 0;
    *(undefined2 *)(iVar1 + 0x1a) = 0;
  }
  else {
    uVar9 = *(short *)(DAT_080071e8 + 0x1a) + 1;
    *(ushort *)(DAT_080071e8 + 0x1a) = uVar9;
    if (*(ushort *)(iVar1 + 0x16) == uVar8) {
      *(undefined *)(iVar1 + 0x12) = 1;
      *(undefined *)(iVar1 + 1) = 0;
      if (100 < uVar9) {
        *(undefined *)(iVar1 + 0x13) = 1;
        uVar8 = (uint)*(byte *)(iVar1 + 0xc);
        if (((uVar8 == 5) || (uVar8 == 6)) && (*(char *)(iVar1 + 0xb) == '\x04')) {
          *(undefined2 *)(iVar1 + 0x1a) = 99;
        }
        else if ((uVar8 - 8 < 0xf) && (*(char *)(iVar1 + 0xb) == '\x04')) {
          *(undefined2 *)(iVar1 + 0x1a) = 0x62;
        }
        else if ((uVar8 == 0x21) && (*(char *)(iVar1 + 0xb) == '\x04')) {
          *(undefined2 *)(iVar1 + 0x1a) = 99;
        }
        else {
          *(undefined2 *)(iVar1 + 0x1a) = 0x5f;
        }
        *(undefined *)(iVar1 + 0x14) = 1;
        *(undefined *)(iVar1 + 0x15) = 1;
      }
    }
    else {
      *(short *)(iVar1 + 0x16) = (short)uVar8;
    }
  }
  if ((*(char *)(iVar1 + 0x14) == '\x01') && (*(char *)(iVar1 + 0x13) == '\x01')) {
    *(undefined *)(iVar1 + 0x14) = 0;
    *(undefined *)(iVar1 + 0x13) = 0;
    *DAT_080071ec = 0;
    *DAT_080071f0 = 0;
    *(undefined *)(iVar1 + 5) = 0;
    puVar5 = DAT_08007200;
    puVar4 = DAT_080071fc;
    puVar3 = DAT_080071f8;
    puVar2 = DAT_080071f4;
    uVar8 = (uint)*(ushort *)(iVar1 + 0x16);
    if (uVar8 != 0x7303) {
      if (uVar8 < 0x7304) {
        if ((((0x400 < uVar8) && (uVar8 != 0x800)) && (uVar8 != 0x1000)) &&
           ((uVar8 != 0x2000 && (uVar8 == 0x4000)))) {
          if (*(char *)(iVar1 + 0x15) == '\x02') {
            *DAT_080071f4 = 0;
            bVar7 = *(char *)(iVar1 + 10) + 1;
            *(byte *)(iVar1 + 10) = bVar7;
            if (6 < bVar7) {
              *(undefined *)(iVar1 + 10) = 1;
            }
            *puVar3 = 1;
            *puVar4 = 0;
          }
          else {
            *(undefined *)(iVar1 + 10) = 0;
            *puVar3 = 0;
            *puVar4 = 0;
            *puVar2 = 0;
          }
          *(undefined *)(iVar1 + 0x15) = 0;
        }
      }
      else if (((int)(uVar8 - 0x7303) < 0x7dff) && (uVar8 - 0x7303 == 0xcfd)) {
        if (*(char *)(iVar1 + 0x15) == '\x02') {
          *DAT_08007200 = 0;
          pcVar6 = DAT_08007204;
          if (*DAT_08007204 == '\x01') {
            *DAT_08007204 = '\x03';
          }
          else {
            *DAT_08007204 = '\x01';
          }
          FUN_08006b48(0x390,DAT_08007204,8);
          FUN_0800a0c0(*pcVar6);
          *DAT_08007208 = *pcVar6;
          *puVar5 = 0;
        }
        *(undefined *)(iVar1 + 0x15) = 0;
      }
    }
  }
  return;
}

