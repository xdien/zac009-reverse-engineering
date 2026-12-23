
void FUN_08007350(void)

{
  if (*(char *)(DAT_08007368 + 10) != '\0') {
    *DAT_0800736c = 5;
    return;
  }
  *DAT_0800736c = 1;
  return;
}

