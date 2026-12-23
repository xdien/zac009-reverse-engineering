#!/usr/bin/env python3
"""Merge manual findings, vector and computed USB callback xrefs into Ghidra inventory."""
import argparse, csv, json
from pathlib import Path

# address | review label | confidence | evidence (instruction xref/site or source)
ANNOTATIONS='''
08000120|boot_reset|high|vector 1; BLX 080025DC and BX 080000EC
080000ec|boot_crt_start|high|SP load and scatter init; computed branch via 080000F8
08000676|boot_scatter_decompress|high|08003DE4 scatter entry; literal zero and backreference runs
08003bec|boot_main|high|080000F6 branch; boot-to-app test and HID loop
08001410|boot_jump_to_application|high|08003C6C callsite; 08001468 literal points to app vectors; indirect branch at 08001464
08002e80|boot_usb_lp_irq|high|slot 36 and branch to 08002DC4
08002dc4|boot_usb_interrupt_dispatch|high|USB ISTR; EP CTR dispatch; reconstructed RAM arrays 20000078/2000005C
08000e88|boot_usb_ep1_out|high|scatter callback pointer 20000078; PMA RX 0x98 and source zero to 08001C7C
08000eb8|boot_usb_ep2_in_complete|high|scatter callback pointer 20000060; clears 64 byte pad buffer
08001c7c|boot_feed_protocol_byte|high|08001CF2 compares 77; 08001CF8 compares EE; IRQ-fed
080027a4|boot_dispatch_completed_frame|high|foreground calls XOR validator then selects A1 or A2
08000848|boot_rx_xor|high|XOR header body incl length and declared payload
08001ba4|boot_a2_dispatch|high|09 group gate; CC branch 08001C02 to 08001C5A
0800282c|boot_build_and_send_response|high|77/EE and XOR/AA; PMA 0x118 EP2
08005100|app_reset|high|vector 1; BLX 08009508 and BX 080050EC
080050ec|app_crt_start|high|SP load and scatter init; computed branch via 080050F8
0800569c|app_scatter_dispatch|high|table 0800D360; listing stronger than raw decompiler on inline literals
080056e0|app_scatter_decompress|high|0800D36C scatter entry; independently decoded startup RAM
0800c1ec|app_main|high|0800C1EC calls VTOR writer; foreground dispatch at 0800C21C
08007a44|app_set_vtor|high|08007A4C writes E000ED08
08007ffc|app_usb_lp_irq|high|slot 36 and branch to 08009F00
08009f00|app_usb_interrupt_dispatch|high|USB ISTR; EP CTR dispatch via RAM arrays 20000084/20000068
08006198|app_usb_ep1_out|high|scatter callback pointer 20000084; PMA 0x98; 080061B6 calls parser with source 0
080061c8|app_usb_ep2_in_complete|high|scatter callback pointer 2000006C; clears 64 byte pad buffer
08007ba0|app_usb_pma_read|high|080061A0; PMA base 40006000
0800a174|app_usb_pma_write|high|builder calls with offset 0x118; PMA base 40006000
08008bd0|app_usb_set_tx_valid|high|builder calls with endpoint number 2; USB endpoint STAT_TX update
08007d78|app_feed_protocol_byte|high|08007DCA 77; 08007DD8 EE; 08007E52 address comparison
08005b2c|app_rx_xor|high|called at 080097B4; XOR header body incl length and payload
080097a4|app_dispatch_completed_frame|high|0800980E to A2 dispatcher; 0800981C to A1
0800802c|app_a2_dispatch|high|08008536 CC; 0800878A suppress flag; 080085EE version read
0800a1a0|app_a1_dispatch|high|groups 03/04 parameter writes; group 09 settings; includes Ghidra-merged tails
0800982c|app_build_and_send_response|high|08009830 sync; 0800983C XOR; transport source in RAM
080098ec|app_build_5A_uart_frame|high|calls USART2 writer 08009A4C; not HID (operational purpose inferred)
08009a4c|app_usart2_byte_tx|high|writes to USART2 via 08009E64; used by 5A builder
08009c30|app_usart2_irq|high|vector 54; receives a separate 7F-prefixed fixed stream
08009c04|app_usart1_irq|high|vector 53; source 2 to generic parser
08009cd8|app_usart3_irq|high|vector 55; source 6 to generic parser
080087fc|app_at_command_workflow|high|AT+RELD/AT+FASSID/etc; peer model unconfirmed
08009ab8|app_init_usarts|high|USART1/2/3 peripheral literals
080067e0|app_i2c_eeprom_write_transaction|high|GPIO bit-bang; A0 plus 16-bit word address
080069a0|app_i2c_eeprom_read_transaction|high|A0 then repeated START plus A1
08006aa4|app_i2c_start|high|GPIOB bits 6/7
08006a68|app_i2c_write_byte|high|PB6/PB7 GPIO access; 8 serial bits
08006a10|app_eeprom_read|high|calls 080069A0
08006b48|app_eeprom_paged_write|high|splits at 64-byte page boundaries; calls 080067E0
08006bc4|app_restore_settings|high|loads EEPROM; link address at 0x14; initializes defaults if needed
08007370|app_select_preset|high|slot 0..6; loads and applies blocks, stores active slot
080073f8|app_preset_block_io|high|presets at EEPROM 0x400+slot*0x1120
080089e0|app_push_output_parameter_blocks|high|10 channels x 36 records over USART2 via 080098EC
0800a0c0|app_input_select_candidate|medium|0..5 mode switch drives PB9 and pushes global settings; connector labels unresolved
0800aaa4|app_auxiliary_commands|high|alternate UART control/parameter handling; raw Ghidra function continues into disjoint code
'''

def main():
    pa=argparse.ArgumentParser(description=__doc__); pa.add_argument('evidence',type=Path);pa.add_argument('layout',type=Path);pa.add_argument('output',type=Path);a=pa.parse_args()
    labels={s.split('|')[0]:s.split('|')[1:] for s in ANNOTATIONS.strip().splitlines()}
    layout=json.loads(a.layout.read_text());scatter=json.loads((a.evidence/'scatter.json').read_text()); extra={}
    for image in ('boot','app'):
        for v in layout[image]['vectors'][1:]:
            if v['inside_image']:
                extra.setdefault(v['target'].lower()[2:],[]).append(v['entry_address']+':'+v['name'])
        for side,values in scatter[image]['callbacks'].items():
            for ep,raw in values.items():
                extra.setdefault(f'{int(raw,16)&~1:08x}',[]).append(f'{image}_EP{ep}_{side.upper()}')
    with (a.evidence/'ghidra_functions.csv').open() as src,a.output.open('w',newline='') as dst:
        reader=csv.DictReader(src); fields=reader.fieldnames+['review_label','confidence','indirect_xrefs','evidence','pseudocode_file']
        wr=csv.DictWriter(dst,fields);wr.writeheader();seen=set()
        for r in reader:
            k=r['entry'];seen.add(k); name,confidence,evidence=labels.get(k,('','unreviewed','Ghidra autoanalysis only'))
            wr.writerow(dict(r,review_label=name,confidence=confidence,indirect_xrefs=' '.join(extra.get(k,[])),evidence=evidence,pseudocode_file=f'evidence/decompiled/{k}.c' if r['decompile_ok']=='true' else ''))
        assert not labels.keys()-seen, sorted(labels.keys()-seen)
if __name__=='__main__':main()
