"""base.py : baseline LibreOffice vs Pages tersimpan (A,B) dan vs PDF buatan Word (C)"""
import json,math,collections,re
b='/tmp/claude-0/s/621075083535/scratchpad/tatalet/'
S={r['path']:r for r in json.load(open(b+'stats.json'))}; pool=set(json.load(open(b+'pool.json')))
def wil(k,n,z=1.96):
    if not n: return (0,0)
    p=k/n; d=1+z*z/n; c=(p+z*z/2/n)/d; h=z*math.sqrt(p*(1-p)/n+z*z/4/n/n)/d; return 100*(c-h),100*(c+h)
def rep(name,rows,fail=0):
    n=len(rows)+fail; 
    if not n: print(name,'n=0'); return
    ex=sum(a==t for a,t in rows); w1=sum(abs(a-t)<=1 for a,t in rows); l,h=wil(ex,n)
    w10=sum(abs(a-t)<=max(1,0.05*t) for a,t in rows)
    print('%-58s n=%4d gagal=%d sama=%4d = %.1f%% [%.1f-%.1f]  <=1: %.1f%%  LO<ref %d LO>ref %d'%(name,n,fail,ex,100*ex/n,l,h,100*w1/n,sum(a<t for a,t in rows),sum(a>t for a,t in rows)))
MC={'calibri','calibri light','cambria','arial','times new roman','courier new','symbol','wingdings','cambria math','carlito','caladea','liberation sans','liberation serif'}
def cov(fs): return all(f.lower() in MC for f in fs)
if __name__=='__main__':
    import os,sys
    for n in ('A','B','Bfull','pool'):
        f=b+n+'.lo.json'
        if not os.path.exists(f): print(n,'belum'); continue
        L=json.load(open(f)); R=[(S[k],v['lo']) for k,v in L.items()]; ok=[(lo,r['Pages']) for r,lo in R if lo]; fl=sum(not lo for r,lo in R)
        rep(n+' LO vs app.xml Pages',ok,fl)
        rep(n+'  Pages=1',[(lo,r['Pages']) for r,lo in R if lo and r['Pages']==1]); rep(n+'  Pages 2-4',[(lo,r['Pages']) for r,lo in R if lo and 2<=r['Pages']<=4]); rep(n+'  Pages>=5',[(lo,r['Pages']) for r,lo in R if lo and r['Pages']>=5])
        rep(n+'  font tertutup',[(lo,r['Pages']) for r,lo in R if lo and cov(r['fonts'])]); rep(n+'  font tak tertutup',[(lo,r['Pages']) for r,lo in R if lo and not cov(r['fonts'])])
        for v in(15,14,12): rep(n+'  compat %d'%v,[(lo,r['Pages']) for r,lo in R if lo and str(r['compat'])==str(v)])
    P=json.load(open(b+'pairs.json')); L=json.load(open(b+'C.lo.json')); rows=[]
    for p in P:
        k='sverrejb__docxide-pdf/tests/fixtures/'+p['case']+'/input.docx'
        if k in L and p['pages']: rows.append((k,L[k]['lo'],p))
    print('C',len(rows)); T=[(lo,p['pages']) for k,lo,p in rows if lo]; rep('C LO vs PDF Word',T,sum(not lo for _,lo,_ in rows))
    for a,z in((1,1),(2,4),(5,9),(10,999)): rep('C  truth %d-%d'%(a,z),[(lo,p['pages']) for k,lo,p in rows if lo and a<=p['pages']<=z])
    rep('C  truth>=2',[(lo,p['pages']) for k,lo,p in rows if lo and p['pages']>=2])
    V=[(k,lo,p) for k,lo,p in rows if lo and k in pool]; rep('C (Word-saved) LO vs PDF Word',[(lo,p['pages']) for k,lo,p in V]); rep('C (Word-saved) LO vs app.xml Pages',[(lo,S[k]['Pages']) for k,lo,p in V]); rep('C (Word-saved) app.xml vs PDF Word',[(S[k]['Pages'],p['pages']) for k,lo,p in V])
    print(P[0]['fonts'],S[rows[0][0]]['fonts'],S[rows[0][0]]['compat'])
