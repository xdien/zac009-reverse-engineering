
void FUN_0800a0c0(undefined4 param_1)

{
  char cVar1;
  int iVar2;
  
  iVar2 = DAT_0800a15c;
  cVar1 = *(char *)(DAT_0800a15c + 0xe);
  if (cVar1 == '\x01') {
    *(undefined *)(DAT_0800a15c + 0xe) = 0;
    FUN_080098ec(9,0,1);
    FUN_0800614e(0x32);
  }
  switch(param_1) {
  case 0:
    FUN_080066a4(DAT_0800a160,0x200);
    break;
  case 1:
    FUN_080066a4(DAT_0800a160,0x200);
    break;
  case 2:
    FUN_080066a8();
    break;
  case 3:
    FUN_080066a4(DAT_0800a160,0x200);
    break;
  case 4:
    FUN_080066a4(DAT_0800a160,0x200);
    break;
  case 5:
    FUN_080066a4(DAT_0800a160,0x200);
    break;
  default:
    FUN_080066a4(DAT_0800a160,0x200);
  }
  FUN_0800614e(10);
  FUN_080098ec(9,0);
  FUN_0800614e(0x32);
  *(char *)(iVar2 + 0xe) = cVar1;
  FUN_080098ec(9,0,1);
  FUN_0800614e(0x32);
  *DAT_0800a164 = 9;
  *DAT_0800a168 = 0;
  *DAT_0800a16c = 1;
  return;
}

