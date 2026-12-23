#!/usr/bin/env python3
import os, json, sys, glob
def load(dirp):
    meta=open(os.path.join(dirp,'metadata')).read()
    files=sorted(glob.glob(os.path.join(dirp,'logic-1-*')), key=lambda p:int(p.rsplit('-',1)[1]))
    raw=b''.join(open(p,'rb').read() for p in files)
    return meta, raw
def decode(raw):
    n=len(raw)
    sda=bytearray((b&1) for b in raw)
    scl=bytearray((b>>1)&1 for b in raw)
    segs=[]; cur=None; bitpos=0; shifter=0; cur_bytes=[]; cur_acks=[]
    def close(st, end):
        nonlocal cur
        if cur is not None:
            cur['stop_type']=st; cur['end_sample']=end; segs.append(cur); cur=None
    prev_s=sda[0]; prev_c=scl[0]
    for i in range(1,n):
        s=sda[i]; c=scl[i]
        if c==1 and prev_c==1:
            if prev_s==1 and s==0:
                close('repeated_start',i)
                cur={'start_sample':i,'bytes':[],'acks':[],'addr7':None,'rw':None,'end_sample':None,'stop_type':None}
                bitpos=0; shifter=0; cur_bytes=[]; cur_acks=[]
                prev_s=s; prev_c=c; continue
            if prev_s==0 and s==1:
                close('stop',i); bitpos=0; shifter=0; prev_s=s; prev_c=c; continue
        if prev_c==0 and c==1 and cur is not None:
            if bitpos<8:
                shifter=(shifter<<1)|s; bitpos+=1
            else:
                cur_bytes.append(shifter); cur_acks.append('ACK' if s==0 else 'NACK')
                if len(cur_bytes)==1:
                    cur['addr7']=shifter>>1; cur['rw']='R' if (shifter&1) else 'W'
                shifter=0; bitpos=0; cur['bytes']=list(cur_bytes); cur['acks']=list(cur_acks)
        prev_s=s; prev_c=c
    close('eof_truncated',n)
    return segs
for dirp in sys.argv[1:]:
    meta,raw=load(dirp)
    print("=== DIR",dirp,"samples",len(raw),"rate line:", [l for l in meta.splitlines() if 'samplerate' in l])
    segs=decode(raw)
    txs=[]
    for s in segs:
        if not s['bytes']: continue
        txs.append({'start':s['start_sample'],'end':s['end_sample'],'addr':s['addr7'],'rw':s['rw'],
                    'data':s['bytes'][1:],'acks':s['acks'],'stop':s['stop_type']})
    print("segments",len(segs),"with_bytes",len(txs))
    from collections import Counter
    print("addr/rw:",Counter((t['addr'],t['rw']) for t in txs).most_common(8))
    # find 0x390 pointer writes and reads
    for idx,t in enumerate(txs):
        if t['addr']==0x50 and t['rw']=='W' and len(t['data'])>=2 and t['data'][0]==0x03 and t['data'][1]==0x90:
            print("PTR 0x0390 write idx",idx,"t",t['start'])
            for j in range(idx+1,min(idx+3,len(txs))):
                print("   ->",j,txs[j]['addr'],txs[j]['rw'],"n",len(txs[j]['data']),"stop",txs[j]['stop'],"acks",txs[j]['acks'],"data",[hex(x) for x in txs[j]['data']])
    # any read from 0x50 >= 20 bytes
    for idx,t in enumerate(txs):
        if t['addr']==0x50 and t['rw']=='R' and len(t['data'])>=16:
            print("LONGREAD idx",idx,"t",t['start'],"n",len(t['data']),"stop",t['stop'],"data",[hex(x) for x in t['data'][:30]])
    json.dump(txs, open(dirp.rstrip('/')+'/../i2caudit_'+os.path.basename(dirp.rstrip('/'))+'.json','w'), indent=1)
