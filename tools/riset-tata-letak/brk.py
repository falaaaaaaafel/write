"""brk.py : cek posisi lastRenderedPageBreak terhadap teks per halaman sebuah PDF"""
import json,re,sys,os,subprocess,zipfile,unicodedata,collections
import xml.etree.ElementTree as ET
from multiprocessing import Pool
b='/tmp/claude-0/s/621075083535/scratchpad/tatalet/'; root='/tmp/claude-0/s/621075083535/scratchpad/corpus/'
W='{http://schemas.openxmlformats.org/wordprocessingml/2006/main}'; MC='{http://schemas.openxmlformats.org/markup-compatibility/2006}'
def norm(s): return re.sub(r'[\s\u00ad\u200b-\u200f\u2028-\u202e\ufeff]+','',unicodedata.normalize('NFKC',s)).replace('\u2011','-').replace('\u2010','-')
def pages(pdf):
    t=subprocess.run(['pdftotext','-raw','-enc','UTF-8',pdf,'-'],capture_output=True,timeout=120).stdout.decode('utf-8','replace')
    p=t.split('\f'); p=p[:-1] if p and not p[-1].strip() else p
    return [norm(x) for x in p]
def marks(path):
    z=zipfile.ZipFile(path); r=ET.fromstring(z.read('word/document.xml')); buf=[]; ms=[]; ln=0
    def walk(e,tb):
        nonlocal ln
        t=e.tag
        if t in(MC+'Fallback',W+'txbxContent',W+'del',W+'moveFrom',W+'instrText',W+'delText',W+'pPr',W+'rPr'): return
        if t==W+'lastRenderedPageBreak': ms.append((ln,tb)); return
        if t==W+'t' and e.text: s=norm(e.text); buf.append(s); ln+=len(s); return
        for c in e: walk(c,tb or t==W+'tbl')
    walk(r,False); return ''.join(buf),ms
def judge(txt,ms,pg,K=22):
    out=[]
    for o,tb in ms:
        a=txt[o:o+K]; bf=txt[max(0,o-K):o]
        if len(a)<8 or len(bf)<8: out.append(('x',tb)); continue
        A={i for i,t in enumerate(pg) if a in t}; B={i for i,t in enumerate(pg) if bf in t}
        if not A or not B: out.append(('x',tb)); continue
        if any(i-1 in B for i in A) and not any((bf+a) in t for t in pg): out.append(('ok',tb))
        elif any((bf+a) in t for t in pg) or (A&B): out.append(('miss',tb))
        else: out.append(('miss' if min(abs(i-1-j) for i in A for j in B)>0 else 'ok',tb))
    return out
def job(x):
    rel,pdf=x
    try:
        txt,ms=marks(root+rel); 
        if not ms or not txt: return None
        pg=pages(pdf); return {'p':rel,'j':judge(txt,ms,pg),'np':len(pg)}
    except Exception as e: return {'p':rel,'err':repr(e)[:90]}
def summ(name,R):
    R=[r for r in R if r]; e=[r for r in R if 'err' in r]; R=[r for r in R if 'j' in r]
    c=collections.Counter(j for r in R for j in r['j']); 
    for lab,f in(('semua',lambda tb:True),('di luar tabel',lambda tb:not tb),('dalam tabel',lambda tb:tb)):
        ok=sum(n for (k,tb),n in c.items() if k=='ok' and f(tb)); ms=sum(n for (k,tb),n in c.items() if k=='miss' and f(tb)); x=sum(n for (k,tb),n in c.items() if k=='x' and f(tb))
        print('%-34s %-14s dok=%d tanda=%d ok=%d miss=%d (%.1f%% dari yg bisa dinilai) tak-ternilai=%d'%(name,lab,len(R),ok+ms+x,ok,ms,100*ok/max(1,ok+ms),x))
    full=sum(all(k!='miss' for k,_ in r['j']) and any(k=='ok' for k,_ in r['j']) for r in R); print('   dokumen tanpa satu pun miss: %d/%d; galat %d'%(full,sum(any(k!='x' for k,_ in r['j']) for r in R),len(e)))
if __name__=='__main__':
    S={r['path']:r for r in json.load(open(b+'stats.json'))}; pool=set(json.load(open(b+'pool.json')))
    P=json.load(open(b+'pairs.json')); L=[]
    for p in P:
        k='sverrejb__docxide-pdf/tests/fixtures/'+p['case']+'/input.docx'
        if p['case'].startswith('scraped/') and k in pool and S[k]['lrpb']>0: L.append((k,root+k.replace('input.docx','reference.pdf'),S[k]['Pages']==p['pages']))
    with Pool(4) as q: R=q.map(job,[x[:2] for x in L])
    json.dump(R,open(b+'brk_word.json','w')); summ('lrpb vs PDF Word',R)
    summ('  .. bila Pages tersimpan = PDF',[r for r,x in zip(R,L) if x[2]]); summ('  .. bila Pages berbeda',[r for r,x in zip(R,L) if not x[2]])
    print([ (r['p'].split('/')[-2],r['err']) for r in R if r and 'err' in r][:5])
