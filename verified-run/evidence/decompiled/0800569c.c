
/* WARNING: Control flow encountered bad instruction data */

ulonglong FUN_0800569c(undefined4 param_1,undefined4 param_2,uint param_3)

{
  int iVar1;
  uint uVar2;
  int iVar3;
  undefined4 *puVar4;
  uint uVar5;
  undefined4 *puVar6;
  int unaff_r6;
  undefined4 *unaff_r7;
  int unaff_r8;
  int unaff_r9;
  int unaff_r10;
  char cVar7;
  ulonglong uVar8;
  
  puVar6 = puRam080056bc;
  for (puVar4 = puRam080056b8; cVar7 = puVar6 <= puVar4, !(bool)cVar7; puVar4 = puVar4 + 4) {
    param_3 = puVar4[2];
    (*(code *)puVar4[3])(*puVar4,puVar4[1]);
  }
  uVar8 = thunk_FUN_0800c1ec();
  uVar5 = (uint)(uVar8 >> 0x20);
  if (cVar7 == '\0') {
    while( true ) {
      do {
        iVar3 = (int)(uVar8 >> 0x20);
        iVar1 = (int)uVar8;
        *(undefined *)(unaff_r6 + iVar1) = *(undefined *)(unaff_r8 + iVar1 + iVar3 * 0x10);
        uVar8 = CONCAT44(iVar3,iVar1 + 1U) & 0xffffffff0000ffff;
      } while ((iVar1 + 1U & 0xffff) < 0x30);
      uVar5 = 0;
      do {
        FUN_08009a90(*(undefined *)(unaff_r6 + uVar5));
        uVar5 = uVar5 + 1 & 0xffff;
      } while (uVar5 < 0x30);
      uVar8 = FUN_0800614e(0x6e);
      puVar6 = (undefined4 *)((int)puVar6 + 1U & 0xffff);
      if (unaff_r7 <= puVar6) break;
      uVar8 = (ulonglong)(uint)((int)puVar6 * 3) << 0x20;
    }
    uVar5 = unaff_r9 - unaff_r10 * (int)unaff_r7;
    if (uVar5 != 0) {
      for (uVar2 = 0; uVar2 < uVar5; uVar2 = uVar2 + 1 & 0xffff) {
        *(undefined *)(unaff_r6 + uVar2) = *(undefined *)((unaff_r9 - uVar5) + unaff_r8 + uVar2);
      }
      for (uVar2 = 0; uVar2 < uVar5; uVar2 = uVar2 + 1 & 0xffff) {
        FUN_08009a90(*(undefined *)(unaff_r6 + uVar2));
      }
      uVar8 = FUN_0800614e(0x6e);
      return uVar8;
    }
    return uVar8;
  }
  if (-1 < (int)uVar8) {
                    /* WARNING: Bad instruction - Truncating control flow here */
    halt_baddata();
  }
  if (0x1f < (int)param_3) {
    return (ulonglong)(uVar5 >> (param_3 - 0x20 & 0xff));
  }
  return CONCAT44(uVar5 >> (param_3 & 0xff),
                  0U >> (param_3 & 0xff) | uVar5 << (0x20 - param_3 & 0xff));
}

