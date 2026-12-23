#!/usr/bin/env python3
import json
from pathlib import Path
m=json.loads(Path('/tmp/backup-live-manifest.json').read_text())
for name in ['version','global_02','global_05','global_06','logical_addr','preset_meta','resend_r31']:
    q=m['queries'][name]; fr=q['frames'][0]
    print(name, 'type',fr['type'],'addr',fr['address'],'group',fr['group'],'index/opcode',fr['opcode'],'selector',fr['selector'],'len',fr['length'])
print('bank04')
for b in range(10):
    q=m['queries'][f'bank_04_block_{b}']; fr=q['frames'][0]
    print(b,'type',fr['type'],'group',fr['group'],'echo index',fr['opcode'],'selector',fr['selector'],'len',fr['length'])
print('bank03')
for b in range(5):
    q=m['queries'][f'bank_03_block_{b}']; fr=q['frames'][0]
    print(b,'type',fr['type'],'group',fr['group'],'echo index',fr['opcode'],'selector',fr['selector'],'len',fr['length'])
