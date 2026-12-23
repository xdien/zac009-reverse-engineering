import sys
rows=[]
for line in open('verified-run/evidence/listing.tsv'):
    p=line.rstrip('\n').split('\t')
    if len(p)>=3 and p[0] != 'address': rows.append(p)

def show(prefix, n=60, start=0):
    m=[r for r in rows if r[0].startswith(prefix)]
    print(f'--- {prefix} matched {len(m)}')
    for r in m[start:start+n]:
        print('\t'.join(r))

def between(a,b):
    lo=int(a,16); hi=int(b,16)
    m=[r for r in rows if lo<=int(r[0],16)<=hi]
    print(f'--- {a}..{b} rows {len(m)}')
    for r in m:
        print('\t'.join(r))

if __name__=='__main__':
    mode=sys.argv[1]
    if mode=='between':
        between(sys.argv[2], sys.argv[3])
    elif mode=='prefix':
        show(sys.argv[2], int(sys.argv[3]) if len(sys.argv)>3 else 60, int(sys.argv[4]) if len(sys.argv)>4 else 0)
