import json,sys,subprocess,collections
sys.path.insert(0,'/tmp/claude-0/s/621075083535/scratchpad/tatalet/scripts')
from base import rep,b,cov
P=json.load(open(b+'pairs.json')); A=json.load(open(b+'C.lo.json')); B=json.load(open(b+'C.cf2.json')); X=[]
for p in P:
    k='sverrejb__docxide-pdf/tests/fixtures/'+p['case']+'/input.docx'
    if k in A and p['pages']: X.append((p['pages'],A[k]['lo'],B[k]['lo'],k,p,B[k]['h']))
CFM={'Calibri','Cambria','CambriaMath','Arial','TimesNewRoman','CourierNew','Aptos','AptosDisplay','Georgia','Verdana','Tahoma','SegoeUI','ArialNarrow','Arial-Black','ComicSansMS','Symbol','Wingdings'}
def base(f): return f.split('-')[0].replace('PSMT','').replace('PS','').replace('MT','') if f!='Arial-Black' else f
def full(p): return all(base(f) in CFM for f in p['fonts'])
def old(p): return all(base(f) in {'Calibri','Arial','TimesNewRoman','CourierNew','Symbol','Wingdings'} for f in p['fonts'])
for nm,f in(('semua',lambda x:1),('>=2 hal',lambda x:x[0]>=2),('font PDF Word semua tertutup CF',lambda x:full(x[4])),('.. dan >=2 hal',lambda x:full(x[4]) and x[0]>=2),('ada font lain',lambda x:not full(x[4])),('hanya Calibri/Arial/TNR/Courier (Carlito+Liberation)',lambda x:old(x[4])),('.. dan >=2 hal',lambda x:old(x[4]) and x[0]>=2)):
    Q=[x for x in X if f(x)]; rep('bawaan  | '+nm,[(x[1],x[0]) for x in Q if x[1]],sum(not x[1] for x in Q)); rep('CF      | '+nm,[(x[2],x[0]) for x in Q if x[2]],sum(not x[2] for x in Q))
print('membaik',sum(x[1]!=x[0]==x[2] for x in X),'memburuk',sum(x[1]==x[0]!=x[2] for x in X))
c=collections.Counter()
for x in X[:60]:
    o=subprocess.run(['pdffonts',b+'lo-cf2/'+x[5]+'/in.pdf'],capture_output=True,text=True).stdout.split('\n')[2:]
    for l in o:
        if l: c[l.split()[0].split('+')[-1]]+=1
print(c.most_common(25))
