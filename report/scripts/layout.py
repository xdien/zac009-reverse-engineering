#!/usr/bin/env python3
"""Derive image bounds, both vector tables, USB descriptors and pointer evidence."""
import argparse, json, struct, zipfile
from pathlib import Path
BASE=0x08000000
CORE=['MSP','Reset','NMI','HardFault','MemManage','BusFault','UsageFault','Reserved','Reserved','Reserved','Reserved','SVCall','DebugMon','Reserved','PendSV','SysTick']
IRQS='WWDG PVD TAMPER RTC FLASH RCC EXTI0 EXTI1 EXTI2 EXTI3 EXTI4 DMA1_Channel1 DMA1_Channel2 DMA1_Channel3 DMA1_Channel4 DMA1_Channel5 DMA1_Channel6 DMA1_Channel7 ADC1_2 USB_HP_CAN_TX USB_LP_CAN_RX0 CAN_RX1 CAN_SCE EXTI9_5 TIM1_BRK TIM1_UP TIM1_TRG_COM TIM1_CC TIM2 TIM3 TIM4 I2C1_EV I2C1_ER I2C2_EV I2C2_ER SPI1 SPI2 USART1 USART2 USART3 EXTI15_10 RTCAlarm USBWakeUp'.split()
def hx(x):return f'0x{x:08X}'
def run(d):
    u16=lambda p:struct.unpack_from('<H',d,p)[0]
    u32=lambda p:struct.unpack_from('<I',d,p)[0]
    words={i: u32(i) for i in range(0,len(d),4)}
    def refs(t):return [hx(BASE+i) for i,v in words.items() if v==BASE+t]
    result={}
    for name,start,limit,dev,cfg,report,lang,strings in [('boot',0,0x4c00,0x3d78,0x3d8a,0x3db3,0x3dd4,(0x3e11,0x3e39)),('app',0x5000,0x10000,0xc46c,0xc47e,0xc4a7,0xc4c8,(0xc4cc,0xc4f4))]:
        device=d[dev:dev+18]; assert device[:2]==b'\x12\x01'
        c=d[cfg:cfg+u16(cfg+2)]; assert c[:2]==b'\x09\x02'
        ends=[]; p=0; report_len=None
        while p<len(c):
            n,t=c[p:p+2]; assert 2<=n<=len(c)-p
            if t==5:ends.append({'address':hx(BASE+cfg+p),'endpoint':f'0x{c[p+2]:02X}','attributes':c[p+3],'wMaxPacketSize':u16(cfg+p+4),'interval':c[p+6]})
            if t==0x21:report_len=u16(cfg+p+7)
            p+=n
        assert report_len and d[report+report_len-1]==0xc0 and d[lang:lang+4]==b'\x04\x03\x09\x04'
        result[name]={'image_range_actual': [hx(BASE+start),hx(BASE+max(i for i in range(start,limit) if d[i]!=255))],
          'vectors':[{'slot':i,'name':n,'entry_address':hx(BASE+start+4*i),'raw':hx(w),'target':hx(w&~1) if i and w else None,'thumb':bool(w&1) if i and w else None,'inside_image':bool(BASE+start<=(w&~1)<BASE+limit) if i and w else None} for i,n in enumerate(CORE+IRQS) if (w:=u32(start+4*i)) or True],
          'usb':{'device_descriptor':hx(BASE+dev),'vid':f'0x{u16(dev+8):04X}','pid':f'0x{u16(dev+10):04X}','bcd_device':f'0x{u16(dev+12):04X}','configuration':hx(BASE+cfg),'report_descriptor':hx(BASE+report),'report_descriptor_hex':d[report:report+report_len].hex(' '),'endpoints':ends,'serial_index':device[16],
          'strings':[{'address':hx(BASE+i),'value':d[i+2:i+d[i]].decode('utf-16le').rstrip('\x00'),'literal_xrefs':refs(i)} for i in strings],
          'literal_xrefs':{hx(BASE+i):refs(i) for i in (dev,cfg,report,lang)}}}
    result['config_bytes']=d[0x4c00:0x4c14].hex(' ')
    return result
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('archive',type=Path);p.add_argument('output',type=Path);a=p.parse_args()
    with zipfile.ZipFile(a.archive) as z:d=z.read('flash_64k.bin')
    a.output.write_text(json.dumps(run(d),indent=2)+'\n')
