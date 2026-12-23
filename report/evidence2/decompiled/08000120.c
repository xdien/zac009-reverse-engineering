
void boot_vector_1(void)

{
  (*DAT_0800013c)();
                    /* WARNING: Could not recover jumptable at 0x08000126. Too many branches */
                    /* WARNING: Treating indirect jump as call */
  (*DAT_08000140)();
  return;
}

