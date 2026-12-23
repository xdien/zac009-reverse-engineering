
void FUN_0800907c(undefined4 param_1,undefined4 *param_2,undefined4 param_3)

{
  undefined4 *puVar1;
  undefined *puVar2;
  undefined uVar3;
  undefined4 uVar4;
  undefined4 *puVar5;
  undefined4 *puVar6;
  undefined4 *puVar7;
  undefined4 *puVar8;
  undefined4 local_30;
  undefined4 local_2c;
  undefined4 local_28;
  
  puVar2 = DAT_08009130;
  puVar1 = DAT_0800912c;
  if (param_2 == DAT_0800912c) {
    *(undefined4 *)(DAT_08009130 + 0x14) = param_3;
  }
  else {
    *(undefined4 *)(DAT_08009130 + 0x14) = *DAT_0800912c;
  }
  puVar5 = DAT_0800912c + 1;
  if (param_2 == puVar5) {
    *(undefined4 *)(puVar2 + 0x18) = param_3;
  }
  else {
    *(undefined4 *)(puVar2 + 0x18) = *puVar5;
  }
  puVar6 = DAT_0800912c + 2;
  local_30 = param_3;
  if (param_2 != puVar6) {
    local_30 = *puVar6;
  }
  puVar7 = DAT_0800912c + 3;
  local_2c = param_3;
  if (param_2 != puVar7) {
    local_2c = *puVar7;
  }
  puVar8 = DAT_0800912c + 4;
  local_28 = param_3;
  if (param_2 != puVar8) {
    local_28 = *puVar8;
  }
  FUN_08006554();
  FUN_08006464(0x34);
  uVar3 = FUN_08006470(param_1);
  *puVar2 = uVar3;
  uVar3 = FUN_080064f8(puVar1,*(undefined4 *)(puVar2 + 0x14));
  *puVar2 = uVar3;
  uVar3 = FUN_080064f8(puVar5,*(undefined4 *)(puVar2 + 0x18));
  *puVar2 = uVar3;
  uVar3 = FUN_080064f8(puVar6,local_30);
  *puVar2 = uVar3;
  uVar3 = FUN_080064f8(puVar7,local_2c);
  *puVar2 = uVar3;
  uVar4 = FUN_080064f8(puVar8,local_28);
  *puVar2 = (char)uVar4;
  FUN_080064e8(uVar4,local_30,local_2c,local_28);
  return;
}

