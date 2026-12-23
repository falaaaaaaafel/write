import json,collections
b='/tmp/claude-0/s/621075083535/scratchpad/tatalet/'
S={r['path']:r for r in json.load(open(b+'stats.json'))}; P=json.load(open(b+'pairs.json')); pool=set(json.load(open(b+'pool.json')))
def rep(name,rows):
    n=len(rows); 
    if not n: print(name,0); return
    ex=sum(a==t for a,t in rows); w1=sum(abs(a-t)<=1 for a,t in rows)
    print('%-52s n=%4d  sama=%4d (%.1f%%)  <=1: %.1f%%  stored<truth %d  stored>truth %d'%(name,n,ex,100*ex/n,100*w1/n,sum(a<t for a,t in rows),sum(a>t for a,t in rows)))
rows=[]
for p in P:
    k='sverrejb__docxide-pdf/tests/fixtures/'+p['case']+'/input.docx'; r=S.get(k)
    if r and 'err' not in r and p['pages']: rows.append((r,p))
print(len(rows),collections.Counter((r['app'],p['case'].split('/')[0]) for r,p in rows).most_common(12))
V=[(r,p) for r,p in rows if r['path'] in pool]
print('Word-saved w/ Pages',len(V))
for g in('scraped/','cases/'):
    G=[(r,p) for r,p in V if p['case'].startswith(g)]
    rep(g+' app.xml Pages vs Word PDF',[(r['Pages'],p['pages']) for r,p in G])
    rep(g+'  .. truth>=2',[(r['Pages'],p['pages']) for r,p in G if p['pages']>=2])
    rep(g+'  .. truth>=5',[(r['Pages'],p['pages']) for r,p in G if p['pages']>=5])
    L=[(r['lrpb']+1,p['pages']) for r,p in G if r['lrpb']>0]
    rep(g+' lrpb+1 vs Word PDF (lrpb>0)',L)
    rep(g+' lrpb+1 vs Pages (lrpb>0)',[(r['lrpb']+1,r['Pages']) for r,p in G if r['lrpb']>0])
G=[(r,p) for r,p in V if p['case'].startswith('scraped/')]
for v in('12.0000','14.0000','15.0000','16.0000'): rep('scraped appver '+v,[(r['Pages'],p['pages']) for r,p in G if r['appver']==v])
print('truth>=2 & lrpb==0:',sum(p['pages']>=2 and r['lrpb']==0 for r,p in G),'of',sum(p['pages']>=2 for r,p in G))
rep('scraped Pages when lrpb>0',[(r['Pages'],p['pages']) for r,p in G if r['lrpb']>0]); rep('scraped Pages when truth>=2 & lrpb==0',[(r['Pages'],p['pages']) for r,p in G if r['lrpb']==0 and p['pages']>=2])
# whole pool lrpb vs pages
A=[S[k] for k in pool]
rep('POOL lrpb+1 vs Pages (lrpb>0)',[(r['lrpb']+1,r['Pages']) for r in A if r['lrpb']>0]); rep('POOL .. no table',[(r['lrpb']+1,r['Pages']) for r in A if r['lrpb']>0 and r['tbl']==0])
print('POOL Pages>=2:',sum(r['Pages']>=2 for r in A),'with lrpb',sum(r['Pages']>=2 and r['lrpb']>0 for r in A),'| Pages==1 & lrpb>0',sum(r['Pages']==1 and r['lrpb']>0 for r in A))
