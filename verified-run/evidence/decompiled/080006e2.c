
uint FUN_080006e2(uint param_1)

{
  return param_1 >> 8 | (param_1 & 0xff) << 8;
}

