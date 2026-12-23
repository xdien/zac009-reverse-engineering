import json
m=json.load(open('backup-20261222-203654/manifest.json'))
print(list(m.keys()))
print(list(m.get('queries',{}).keys()))
print({k:v for k,v in m.items() if k!='queries'})
