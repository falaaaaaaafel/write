"""fine.py : LO vs PDF Word pada tingkat paragraf, baris, awal halaman (sampel C)"""
import json,re,sys,subprocess,collections,statistics as st
sys.path.insert(0,'/tmp/claude-0/s/621075083535/scratchpad/tatalet/scripts')
from brk import norm,pages,marks,judge,root,b,W,MC as MCN
from multiprocessing import Pool
import zipfile, xml.etree.ElementTree as ET
def lines(pdf):
    t=subprocess.run(['pdftotext','-layout','-enc','UTF-8',pdf,'-'],capture_output=True,timeout=120).stdout.decode('utf-8','replace')
    p=t.split('\f'); return [[norm(l) for l in x.split('\n') if len(norm(l))>=12] for x in p]
def paras(path):
    r=ET.fromstring(zipfile.ZipFile(path).read('word/document.xml')); out=[]
    def tx(e,buf):
        t=e.tag
        if t in(MCN+'Fallback',W+'txbxContent',W+'del',W+'moveFrom',W+'instrText',W+'delText',W+'pPr',W+'rPr'): return
        if t==W+'t' and e.text: buf.append(e.text); return
        for c in e: tx(c,buf)
    for p in r.iter(W+'p'):
        bf=[]; tx(p,bf); s=norm(''.join(bf))
        if len(s)>=20: out.append(s)
    return out
def job(x):
    rel,wp,lp=x
    try:
        W1,L1=pages(wp),pages(lp); res={'p':rel,'nw':len(W1),'nl':len(L1)}
        ps=paras(root+rel); c=collections.Counter(s[:40] for s in ps); same=n=0; off=[]
        jw,jl='\x00'.join(W1),'\x00'.join(L1)
        for s in ps:
            k=s[:24]
            if c[s[:40]]>1: continue
            if jw.count(k)!=1 or jl.count(k)!=1: continue
            a=jw[:jw.index(k)].count('\x00'); q=jl[:jl.index(k)].count('\x00'); n+=1; same+=a==q; off.append(q-a)
        res.update(pn=n,ps=same)
        # awal halaman: teks pertama paragraf/baris pada halaman Word yang juga awal halaman LO -> pakai penanda dari Word: potongan 22 char di awal badan
        lw,ll=lines(wp),lines(lp); A=collections.Counter(l for p in lw for l in p); B=collections.Counter(l for p in ll for l in p)
        res.update(ln=sum(A.values()),ls=sum((A&B).values()))
        t,ms=marks(root+rel); res['j']=judge(t,ms,L1) if ms else []; res['jw']=judge(t,ms,W1) if ms else []
        return res
    except Exception as e: return {'p':rel,'err':repr(e)[:100]}
if __name__=='__main__':
    P=json.load(open(b+'pairs.json')); L=json.load(open(b+'C.cf2.json')); X=[]
    for p in P:
        k='sverrejb__docxide-pdf/tests/fixtures/'+p['case']+'/input.docx'
        if k in L and p['pages'] and L[k]['lo']: X.append((k,root+k.replace('input.docx','reference.pdf'),b+'lo-cf2/'+L[k]['h']+'/in.pdf'))
    with Pool(3) as q: R=q.map(job,X)
    json.dump(R,open(b+'fine_cf2.json','w')); e=[r for r in R if 'err' in r]; R=[r for r in R if 'err' not in r]; print(len(R),'galat',len(e),e[:2])
    def show(nm,Q):
        a=[r['ps']/r['pn'] for r in Q if r['pn']>=5]; l=[r['ls']/r['ln'] for r in Q if r['ln']>=10]
        print('%-34s dok=%d paragraf sehalaman: mikro %.1f%% median-dok %.1f%% | baris identik: mikro %.1f%% median-dok %.1f%% p25 %.1f%% (dok %d)'%(nm,len(Q),100*sum(r['ps'] for r in Q)/max(1,sum(r['pn'] for r in Q)),100*st.median(a),100*sum(r['ls'] for r in Q)/max(1,sum(r['ln'] for r in Q)),100*st.median(l),100*st.quantiles(l,n=4)[0],len(l)))
    show('semua',R); show('Word>=2 hal',[r for r in R if r['nw']>=2]); show('Word>=5 hal',[r for r in R if r['nw']>=5]); show('Word>=10 hal',[r for r in R if r['nw']>=10])
    ok=[r for r in R if r['nw']==r['nl'] and r['nw']>=2]; show('>=2, jumlah hal sama',ok); print('hal sama & semua paragraf sehalaman:',sum(r['ps']==r['pn'] for r in ok),'/',len(ok),' dari',sum(r['nw']>=2 for r in R))
    for nm,key in(('lrpb vs LO','j'),('lrpb vs PDF Word','jw')):
        c=collections.Counter(k for r in R for k in r[key]); 
        for lab,f in(('semua',lambda tb:1),('luar tabel',lambda tb:not tb),('dalam tabel',lambda tb:tb)):
            o=sum(n for (k,tb),n in c.items() if k=='ok' and f(tb)); m=sum(n for (k,tb),n in c.items() if k=='miss' and f(tb)); print(nm,lab,o,m,'%.1f%%'%(100*o/max(1,o+m)))
