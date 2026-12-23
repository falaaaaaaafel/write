"""pitch.py : jarak antar-baseline di PDF buatan Word dibagi tinggi baris tunggal menurut metrik font"""
import sys,json,collections,logging
logging.disable(50); sys.path.insert(0,'/tmp/claude-0/s/621075083535/scratchpad/tatalet/pylib')
from pypdf import PdfReader
from multiprocessing import Pool
b='/tmp/claude-0/s/621075083535/scratchpad/tatalet/'; fx='/tmp/claude-0/s/621075083535/scratchpad/corpus/sverrejb__docxide-pdf/tests/fixtures/'
# (win asc+desc, celah luar max(0,(hhea asc-desc+gap)-(win))) per em; dari font padanan bermetrik sama
H={'Calibri':(0.952+0.269,0.0),'ArialMT':(0.905+0.212,0.033),'TimesNewRomanPSMT':(0.891+0.216,0.042),'Aptos':(0.939+0.282,0.0),'Verdana':(1.005+0.210,0.0),'Tahoma':(1.000+0.207,0.0),'Cambria':(0.950+0.222,0.0),'Georgia':(0.917+0.219,0.0)}
def job(p):
    out=collections.Counter()
    try:
        for pg in PdfReader(fx+p+'/reference.pdf').pages[:12]:
            L=[]
            def v(t,cm,tm,fd,fs):
                if t.strip() and fd: 
                    n=str(fd.get('/BaseFont','')).split('+')[-1].lstrip('/'); x=tm[4]*cm[0]+tm[5]*cm[2]+cm[4]; y=tm[4]*cm[1]+tm[5]*cm[3]+cm[5]; s=abs(fs*tm[3]*cm[3]) if tm[1]==0 else 0; L.append((round(y,2),n,round(s*2)/2,x))
            pg.extract_text(visitor_text=v)
            Y={}
            for y,n,s,x in L: Y.setdefault(y,[]).append((n,s,x))
            ys=sorted(Y,reverse=True)
            for a,c in zip(ys,ys[1:]):
                A={q[:2] for q in Y[a]}; C={q[:2] for q in Y[c]}
                if len(A)==1 and A==C and abs(min(q[2] for q in Y[a])-min(q[2] for q in Y[c]))<1:
                    n,s=next(iter(A)); d=a-c
                    if n in H and s>=8 and 0.8*s<d<3*s: out[(n,s,round(d,2))]+=1
    except Exception as e: out['err']+=1
    return out
if __name__=='__main__':
    P=[p['case'] for p in json.load(open(b+'pairs.json')) if p['case'].startswith('scraped')]
    T=collections.Counter()
    with Pool(3) as q:
        for o in q.imap_unordered(job,P): T.update(o)
    print('galat',T.pop('err',0),'pasangan baris',sum(T.values()))
    for n in H:
        R=collections.Counter(); t=0
        for (m,s,d),c in T.items():
            if m!=n: continue
            t+=c; h=(H[n][0]+H[n][1])*s; R[round(d/h,2)]+=c
        near={k:sum(c for r,c in R.items() if abs(r-k)<=0.011) for k in(1.0,1.08,1.15,1.5,2.0)}
        h0=H[n][0]/(H[n][0]+H[n][1]); print('%-18s baris=%6d'%(n,t),'puncak',R.most_common(6),'| dekat kelipatan',{k:'%.0f%%'%(100*v/max(1,t)) for k,v in near.items()},'| rasio bila tanpa celah luar %.3f'%h0)
    # contoh spesifik
    for n,s in(('ArialMT',10.0),('TimesNewRomanPSMT',12.0),('Calibri',11.0),('Aptos',12.0)): print(n,s,[(d,c) for (m,z,d),c in sorted(T.items(),key=lambda x:-x[1]) if m==n and z==s][:8])
