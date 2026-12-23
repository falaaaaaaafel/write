import json,random,collections
b='/tmp/claude-0/s/621075083535/scratchpad/tatalet/'
R=json.load(open(b+'stats.json')); seen=set(); pool=[]
for r in sorted(R,key=lambda r:r['path']):
    if 'err' in r or r['sha'] in seen: continue
    seen.add(r['sha'])
    if r['app']=='Microsoft Office Word' and r['appver'] in('12.0000','14.0000','15.0000','16.0000') and r['Pages'] and r['Pages']>0 and not r['pydocx'] and r['path'].lower().endswith('.docx') and r['txt']>0: pool.append(r)
print('pool',len(pool),'pages>=2',sum(r['Pages']>=2 for r in pool),'pages>=2&lrpb',sum(r['Pages']>=2 and r['lrpb']>0 for r in pool))
print(collections.Counter(min(r['Pages'],10) for r in pool)); print(collections.Counter(r['repo'] for r in pool).most_common())
rng=random.Random(20261223); A=rng.sample(pool,100); mp=[r for r in pool if r['Pages']>=2 and r['lrpb']>0]; B=rng.sample(mp,min(100,len(mp)))
json.dump([r['path'] for r in A],open(b+'A.json','w')); json.dump([r['path'] for r in B],open(b+'B.json','w')); json.dump([r['path'] for r in mp],open(b+'Bfull.json','w'))
json.dump([r['path'] for r in pool],open(b+'pool.json','w'))
P=json.load(open(b+'pairs.json')); json.dump(['sverrejb__docxide-pdf/tests/fixtures/'+p['case']+'/input.docx' for p in P if p['case'].startswith('scraped/')],open(b+'C.json','w'))
