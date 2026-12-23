
void FUN_080021d4(undefined4 param_1,undefined4 *param_2,undefined4 param_3)

{
  undefined *puVar1;
  undefined uVar2;
  undefined4 uVar3;
  undefined4 uVar4;
  undefined4 uVar5;
  undefined4 *puVar6;
  undefined4 *puVar7;
  undefined4 *puVar8;
  undefined4 *puVar9;
  
  puVar1 = DAT_08002284;
  puVar8 = DAT_08002280 + 1;
  puVar7 = DAT_08002280 + 2;
  puVar6 = DAT_08002280 + 3;
  puVar9 = DAT_08002280 + 4;
  if (param_2 == DAT_08002280) {
    *(undefined4 *)(DAT_08002284 + 8) = param_3;
LAB_0800220a:
    *(undefined4 *)(puVar1 + 0xc) = *puVar8;
    uVar3 = param_3;
    if (((param_2 == puVar7) || (uVar3 = *puVar7, uVar4 = param_3, param_2 != puVar6)) &&
       (uVar4 = *puVar6, uVar5 = param_3, param_2 == puVar9)) goto LAB_08002234;
  }
  else {
    *(undefined4 *)(DAT_08002284 + 8) = *DAT_08002280;
    if (param_2 != puVar8) goto LAB_0800220a;
    *(undefined4 *)(puVar1 + 0xc) = param_3;
    uVar3 = *puVar7;
    uVar4 = *puVar6;
  }
  uVar5 = *puVar9;
LAB_08002234:
  FUN_080011e0();
  FUN_08001110(0x34);
  uVar2 = FUN_0800111c(param_1);
  *puVar1 = uVar2;
  uVar2 = FUN_08001190(DAT_08002280,*(undefined4 *)(puVar1 + 8));
  *puVar1 = uVar2;
  uVar2 = FUN_08001190(puVar8,*(undefined4 *)(puVar1 + 0xc));
  *puVar1 = uVar2;
  uVar2 = FUN_08001190(puVar7,uVar3);
  *puVar1 = uVar2;
  uVar2 = FUN_08001190(puVar6,uVar4);
  *puVar1 = uVar2;
  uVar3 = FUN_08001190(puVar9,uVar5);
  *puVar1 = (char)uVar3;
  FUN_08001180(uVar3,param_1,param_2,param_3);
  return;
}

