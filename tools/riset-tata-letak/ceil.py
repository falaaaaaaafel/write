import json,math
b='/tmp/claude-0/s/621075083535/scratchpad/tatalet/'
S={r['path']:r for r in json.load(open(b+'stats.json'))}; pool=set(json.load(open(b+'pool.json')))
R=[]
for p in json.load(open(b+'pairs.json')):
    k='sverrejb__docxide-pdf/tests/fixtures/'+p['case']+'/input.docx'
    if k in pool and p['case'].startswith('scraped/'): R.append((S[k],p['pages']))
w=lambda k,n,z=1.96:[round(100*x,1) for x in ((k/n+z*z/2/n+s*z*math.sqrt(k/n*(1-k/n)/n+z*z/4/n/n))/(1+z*z/n) for s in(-1,1))]
print(list(R[0][0].keys())[:40])
def ok(r):
    wd=r.get('Words') or 0; return r['lrpb']+1<=1.5*r['Pages']+1 and wd<=900*r['Pages']
def rep(n,X):
    k=sum(r['Pages']==t for r,t in X); print(n,k,len(X),round(100*k/len(X),1),w(k,len(X)),'<=1',round(100*sum(abs(r['Pages']-t)<=1 for r,t in X)/len(X),1))
rep('semua',R); rep('saring',[x for x in R if ok(x[0])]); rep('dibuang',[x for x in R if not ok(x[0])])
rep('B-like Pages>=2&lrpb',[x for x in R if x[0]['Pages']>=2 and x[0]['lrpb']>0]); rep('.. saring',[x for x in R if x[0]['Pages']>=2 and x[0]['lrpb']>0 and ok(x[0])])
