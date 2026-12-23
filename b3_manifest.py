#!/usr/bin/env python3
import json
from pathlib import Path
ROOT = Path('/home/xdien/.hermes/cache/scratch/zac009')
m = json.loads((ROOT / 'python-zac009/export-01/manifest.json').read_text())
for bank in ('03', '04'):
    print('bank', bank, 'blocks', len(m['banks'][bank]['blocks']))
    for b in m['banks'][bank]['blocks']:
        print(' ', b['index'], hex(b['live_ram_address']), b['expected_size'], b['status'], b['sha256'][:16])
