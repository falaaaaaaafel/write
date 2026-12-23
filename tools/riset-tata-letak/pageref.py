"""pageref.py : nomor PAGEREF tersimpan (entri TOC) vs halaman fisik bookmark di PDF Word dan di PDF LO"""
import json,re,sys,zipfile,collections
import xml.etree.ElementTree as ET
sys.path.insert(0,'/tmp/claude-0/s/621075083535/scratchpad/tatalet/scripts')
from brk import norm,pages,root,b,W,MC
P=json.load(open(b+'pairs.json')); L=json.load(open(b+'C.lo.json')); S={r['path']:r for r in json.load(open(b+'stats.json'))}
tot=collections.Counter(); D=[]
for p in P:
    k='sverrejb__docxide-pdf/tests/fixtures/'+p['case']+'/input.docx'
    if k not in L: continue
    x=zipfile.ZipFile(root+k).read('word/document.xml'); r=ET.fromstring(x); pend={}; bm={}; refs=[]; st=[]
    for para in r.iter(W+'p'):
        txt=[]; names=[]
        for e in para.iter():
            if e.tag==W+'bookmarkStart': names.append(e.get(W+'name'))
            elif e.tag==W+'fldChar':
                t=e.get(W+'fldCharType')
                if t=='begin': st.append(['','',0])
                elif t=='separate' and st: st[-1][2]=1
                elif t=='end' and st:
                    f=st.pop(); m=re.match(r'\s*PAGEREF\s+(\S+)',f[0])
                    if m and re.fullmatch(r'\s*\d+\s*',f[1]): refs.append((m.group(1),int(f[1])))
            elif e.tag==W+'instrText' and st: st[-1][0]+=e.text or ''
            elif e.tag==W+'t':
                txt.append(e.text or '')
                if st and st[-1][2]: st[-1][1]+=e.text or ''
        s=norm(''.join(txt))
        for n in names: bm.setdefault(n,s)
    if len(refs)<3: continue
    def ev(pdf):
        pg=pages(pdf); d=[]
        for n,v in refs:
            s=bm.get(n,'')[:40]
            if len(s)<6: continue
            hit=[i+1 for i,t in enumerate(pg) if s in t]
            if not hit: continue
            d.append((v,hit[-1]))
        if not d: return None
        off,c=collections.Counter(a-h for a,h in d).most_common(1)[0]; return len(d),sum(a==h for a,h in d),c,sum(abs(a-h-off)<=1 for a,h in d),off
    D.append((p['case'].split('/')[-1],p['pages'],S[k]['Pages'],len(refs),ev(root+k.replace('input.docx','reference.pdf')),ev(b+'lo/'+L[k]['h']+'/in.pdf')))
for nm,i in(('PDF Word',4),('LO',5)):
    Q=[d for d in D if d[i]]; n=sum(d[i][0] for d in Q); print(nm,'dok',len(Q),'entri',n,'= halaman fisik %.1f%%'%(100*sum(d[i][1] for d in Q)/n),'= sesudah geser tetap per dok %.1f%%'%(100*sum(d[i][2] for d in Q)/n),'<=1 %.1f%%'%(100*sum(d[i][3] for d in Q)/n),'dok semua cocok',sum(d[i][0]==d[i][2] for d in Q))
G=[d for d in D if d[1]==d[2] and d[4]]; n=sum(d[4][0] for d in G); print('bila Pages=PDF: dok',len(G),'entri',n,'%.1f%%'%(100*sum(d[4][2] for d in G)/n),'dok semua cocok',sum(d[4][0]==d[4][2] for d in G))
for d in D: print(d)
