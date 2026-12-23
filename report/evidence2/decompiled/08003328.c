
undefined8 FUN_08003328(int *param_1,int param_2,int param_3,uint param_4,uint param_5,int param_6)

{
  uint uVar1;
  char cVar2;
  int iVar3;
  int iVar4;
  int iVar5;
  undefined4 uVar6;
  uint uVar7;
  undefined4 uVar8;
  bool bVar9;
  undefined uVar10;
  longlong lVar11;
  undefined8 uVar12;
  longlong lVar13;
  
  if (param_3 == 0 && param_4 == 0) {
    if (param_6 == 1) {
      param_5 = ~param_5;
    }
    else {
      param_5 = 0;
    }
    *param_1 = (int)&DAT_08003480;
    param_1[1] = param_5;
    param_1[2] = 1;
    param_1[3] = param_6;
  }
  else {
    iVar5 = (int)(((param_4 >> 0x14) - 0x3ff) * 0x4d10) >> 0x10;
    do {
      while( true ) {
        if (param_6 == 1) {
          uVar1 = -param_5;
        }
        else {
          uVar1 = (iVar5 - param_5) + 1;
        }
        lVar11 = (ulonglong)DAT_08003478 << 0x20;
        lVar13 = (ulonglong)DAT_0800347c << 0x20;
        uVar7 = uVar1;
        if ((int)uVar1 < 0) {
          uVar7 = -uVar1;
          lVar13 = (ulonglong)DAT_0800347c << 0x20;
          lVar11 = (ulonglong)DAT_08003478 << 0x20;
        }
        while( true ) {
          uVar6 = (undefined4)((ulonglong)lVar11 >> 0x20);
          uVar8 = (undefined4)((ulonglong)lVar13 >> 0x20);
          if (uVar7 == 0) break;
          if ((uVar7 & 1) != 0) {
            lVar13 = FUN_08000144((int)lVar13,uVar8,(int)lVar11,uVar6);
          }
          lVar11 = FUN_08000144((int)lVar11,uVar6);
          uVar7 = (int)uVar7 >> 1;
        }
        uVar10 = 1;
        if ((int)uVar1 < 0) {
          uVar12 = FUN_08000144();
        }
        else {
          uVar12 = FUN_08000228(param_3,param_4,(int)lVar13,uVar8);
        }
        bVar9 = true;
        FUN_080005c8();
        if ((bool)uVar10 && !bVar9) {
          FUN_0800044a((int)uVar12,(int)((ulonglong)uVar12 >> 0x20),0,DAT_08003488);
          lVar13 = FUN_08000598();
        }
        else {
          lVar13 = -1;
        }
        for (iVar4 = 0x10; (lVar13 != 0 && (-1 < iVar4)); iVar4 = iVar4 + -1) {
          cVar2 = '\n';
          lVar13 = FUN_08000332();
          *(char *)(param_2 + iVar4) = cVar2 + '0';
        }
        iVar3 = 0x11 - (iVar4 + 1);
        if (param_6 != 1) break;
        if (lVar13 == 0) {
          iVar5 = (iVar3 - param_5) + -1;
          goto LAB_08003468;
        }
        param_5 = 0x11;
        param_6 = 0;
      }
      bVar9 = true;
      if ((lVar13 == 0) && (iVar3 <= (int)param_5)) {
        if (iVar3 < (int)param_5) {
          bVar9 = false;
          iVar5 = iVar5 + -1;
        }
      }
      else {
        bVar9 = false;
        iVar5 = iVar5 + 1;
      }
    } while (!bVar9);
LAB_08003468:
    param_1[2] = iVar3;
    param_1[3] = param_6;
    *param_1 = iVar4 + 1 + param_2;
    param_1[1] = iVar5;
  }
  return CONCAT44(param_2,param_1);
}

