import json,collections
R=json.load(open('/tmp/claude-0/s/621075083535/scratchpad/tatalet/stats.json'))
D=collections.defaultdict(list)
for r in R: D[r['repo']].append(r)
W=lambda r:(r.get('app') or '') in('Microsoft Office Word','Microsoft Macintosh Word','Microsoft Word')
M=lambda r:r.get('app')=='Microsoft Office Word'
print('%-42s %5s %5s %5s %5s %5s %5s %5s %5s'%('repo','docx','uniq','rusak','app','MSOW','MacW','lrpb','both'))
T=[0]*8
for k in sorted(D,key=lambda k:-len(D[k])):
    v=D[k]; row=[len(v),len({r.get('sha') for r in v}),sum('err' in r for r in v),sum(bool(r.get('hasapp')) for r in v),sum(M(r) for r in v),sum(r.get('app')=='Microsoft Macintosh Word' for r in v),sum(r.get('lrpb',0)>0 for r in v),sum(r.get('lrpb',0)>0 and M(r) for r in v)]
    T=[a+b for a,b in zip(T,row)]
    print('%-42s'%k,*('%5d'%x for x in row))
print('%-42s'%'TOTAL',*('%5d'%x for x in T)); print('unique sha',len({r.get('sha') for r in R}))
print(collections.Counter(r.get('app') for r in R).most_common(25))
print(collections.Counter((r.get('app'),r.get('appver')) for r in R if W(r)).most_common(20))
print('compat',collections.Counter(r.get('compat') for r in R if M(r)).most_common())
