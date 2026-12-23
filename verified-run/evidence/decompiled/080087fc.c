
/* WARNING: Globals starting with '_' overlap smaller symbols at the same address */

void FUN_080087fc(int param_1,undefined4 param_2,int param_3)

{
  int iVar1;
  undefined4 *puVar2;
  byte bVar3;
  undefined4 uVar4;
  uint uVar5;
  undefined auStack_44 [32];
  undefined4 local_24;
  undefined4 uStack_20;
  undefined4 local_1c;
  
  iVar1 = DAT_08008960;
  local_24 = DAT_08008954;
  uStack_20 = DAT_08008958;
  local_1c = DAT_0800895c;
  *(undefined *)(DAT_08008960 + 0xf) = 1;
  FUN_08007f20(&DAT_08008964,&DAT_0800895c,100,1);
  FUN_08007f20(&DAT_08008964,&DAT_0800895c,100,1);
  bVar3 = FUN_08007f20(&DAT_08008970,&DAT_0800896c,500,1);
  *(byte *)(iVar1 + 0xf) = bVar3 & *(byte *)(iVar1 + 0xf);
  bVar3 = FUN_08007f20(&DAT_0800896c,&DAT_08008974,500,1);
  *(byte *)(iVar1 + 0xf) = bVar3 & *(byte *)(iVar1 + 0xf);
  FUN_0800614e(100);
  if (param_1 == 0) {
    if (param_3 == 1) {
      FUN_08005156(auStack_44,0x20);
      uVar5 = 0;
      do {
        *(undefined *)((int)&local_24 + uVar5) = *(undefined *)(_DAT_080089a8 + uVar5);
        uVar5 = uVar5 + 1 & 0xff;
      } while (uVar5 < 8);
      FUN_0800b8b0(auStack_44,s_AT_FASSID__080089ab + 1);
      FUN_0800516c(auStack_44,param_2);
      FUN_0800516c(auStack_44,&DAT_080089b8);
      FUN_0800516c(auStack_44,&local_24);
      FUN_0800516c(auStack_44,&DAT_080089bc);
      bVar3 = FUN_08007f20(auStack_44,&DAT_08008974,6000,1);
      *(byte *)(iVar1 + 0xf) = bVar3 & *(byte *)(iVar1 + 0xf);
      bVar3 = FUN_08007f20(s_AT_FTCPTO_300_080089c0,&DAT_08008974,6000,1);
      *(byte *)(iVar1 + 0xf) = bVar3 & *(byte *)(iVar1 + 0xf);
      bVar3 = FUN_08007f20(s_AT_FMAXSK_1_080089d0,&DAT_08008974,6000,1);
      *(byte *)(iVar1 + 0xf) = bVar3 & *(byte *)(iVar1 + 0xf);
      bVar3 = FUN_08007f20(s_AT_RELD_08008978,&DAT_08008974,7000,1);
      *(byte *)(iVar1 + 0xf) = bVar3 & *(byte *)(iVar1 + 0xf);
    }
    else {
      uVar4 = FUN_08005184(DAT_08008984);
      FUN_08005156(DAT_08008984,uVar4);
      puVar2 = DAT_08008984;
      *DAT_08008984 = DAT_08008988;
      bVar3 = FUN_08007f20(s_AT_FASSID_08008990,puVar2,4000,0);
      *(byte *)(iVar1 + 0xf) = bVar3 & *(byte *)(iVar1 + 0xf);
      FUN_08007f20(s_AT_ENTM_0800899c,&DAT_0800895c,100,1);
    }
  }
  else if (param_1 == 1) {
    bVar3 = FUN_08007f20(s_AT_RELD_08008978,&DAT_08008974,10000,1);
    *(byte *)(iVar1 + 0xf) = bVar3 & *(byte *)(iVar1 + 0xf);
  }
  return;
}

