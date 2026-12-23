#!/usr/bin/env python3
import json, hashlib
from pathlib import Path
ROOT = Path('/home/xdien/.hermes/cache/scratch/zac009')
current = json.loads(Path('/tmp/backup-live-manifest.json').read_text())
export_dir = ROOT / 'python-zac009/export-01'
oldm = json.loads((export_dir / 'manifest.json').read_text())
oldagg = (export_dir / 'all-banks.bin').read_bytes()

print('current manifest sha256 field:', current.get('sha256'))
print('current timestamp:', current.get('timestamp'))
print('current hid:', current.get('hid_node'), current.get('serial'), current.get('vid_pid'))
print('global queries:')
for k in ['global_02','global_05','global_06','logical_addr','preset_meta','resend_r31']:
    q=current['queries'][k]
    print(' ', k, 'len=',q['length'],'payload=',q['payload_bytes'][:160], ('...' if len(q['payload_bytes'])>160 else ''))
print('\ncurrent bank 04 blocks:')
hashes=[]
for blk in range(10):
    p=bytes.fromhex(current['queries'][f'bank_04_block_{blk}']['payload_bytes'])
    hashes.append(hashlib.sha256(p).hexdigest()[:16])
    print(' ', blk, 'len', len(p), 'sha', hashes[-1], 'r31', p[0xf8:0x100].hex(), 'r32', p[0x100:0x108].hex(), 'r33', p[0x108:0x110].hex())
print('unique current 04 hashes:', len(set(hashes)))
print('\ncurrent bank 03 block 0 first 32:', bytes.fromhex(current['queries']['bank_03_block_0']['payload_bytes'])[:32].hex())
print('unique current 03 hashes:', len({hashlib.sha256(bytes.fromhex(current['queries'][f'bank_03_block_{b}']['payload_bytes'])).hexdigest() for b in range(5)}))

print('\nold export bank04:')
old_blocks=[]
for i in range(10):
    info=oldm['banks']['04']
    # derive block from all-banks by manifest aggregate offset
    off=info['blocks'][i]['packed_aggregate_offset']
    stride=0x128
    p=oldagg[off:off+stride]
    old_blocks.append(p)
    print(' ', i, 'r31', p[0xf8:0x100].hex(), 'r32', p[0x100:0x108].hex(), 'r33', p[0x108:0x110].hex())
print('old unique blocks:', len({hashlib.sha256(p).hexdigest() for p in old_blocks}))
cur0=bytes.fromhex(current['queries']['bank_04_block_0']['payload_bytes'])
print('\ncurrent block0 == old block4:', cur0 == old_blocks[4])
for i,p in enumerate(old_blocks):
    if cur0==p: print('current block0 matches old block',i)
print('current block0 == flash template block4?', cur0 == (ROOT/'input/flash_64k.bin').read_bytes()[0xc58e+4*0x128:0xc58e+5*0x128])
print('old block4 == flash template block4?', old_blocks[4] == (ROOT/'input/flash_64k.bin').read_bytes()[0xc58e+4*0x128:0xc58e+5*0x128])
# print all r31 values current/old
print('\nsummary r31+0/+2/+6:')
for label, blocks in [('current',[bytes.fromhex(current['queries'][f'bank_04_block_{b}']['payload_bytes']) for b in range(10)]),('old',old_blocks)]:
    print(label, '+0', [p[0xf8] for p in blocks], '+2', [int.from_bytes(p[0xfa:0xfc],'little') for p in blocks], '+6', [p[0xfe] for p in blocks])
