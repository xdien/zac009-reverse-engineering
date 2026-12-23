
void thunk_FUN_080089e0(void)

{
  undefined uVar1;
  int iVar2;
  int iVar3;
  byte bVar4;
  byte bVar5;
  
  iVar2 = DAT_08008a58;
  *(undefined *)(DAT_08008a58 + 5) = 1;
  iVar3 = DAT_08008a5c;
  uVar1 = *(undefined *)(DAT_08008a5c + 0xe);
  *(undefined *)(DAT_08008a5c + 0xe) = 0;
  FUN_080098ec(9,0,1);
  FUN_0800614e(5);
  FUN_080098ec(9,0);
  FUN_0800614e(5);
  bVar5 = 0;
  do {
    bVar4 = 0;
    do {
      FUN_080098ec(4,bVar5,bVar4);
      FUN_0800614e(10);
      bVar4 = bVar4 + 1;
    } while (bVar4 < 0x24);
    bVar5 = bVar5 + 1;
  } while (bVar5 < 10);
  *(undefined *)(iVar3 + 0xe) = uVar1;
  FUN_080098ec(9,0,1);
  FUN_0800614e(10);
  *(undefined *)(iVar2 + 5) = 0;
  return;
}

