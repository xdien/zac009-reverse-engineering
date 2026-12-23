
void FUN_08007a58(void)

{
  *DAT_08007a6c = *DAT_08007a6c & 0x700 | DAT_08007a70;
  DataSynchronizationBarrier(0);
  do {
                    /* WARNING: Do nothing block with infinite loop */
  } while( true );
}

