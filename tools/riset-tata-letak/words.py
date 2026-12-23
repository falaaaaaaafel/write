"""words.py : Words/Characters/Paragraphs di app.xml vs hitungan dari document.xml; NUMPAGES cache; PAGEREF cache vs PDF Word"""
import json,re,zipfile,collections,statistics as st,sys
import xml.etree.ElementTree as ET
from multiprocessing import Pool
b='/tmp/claude-0/s/621075083535/scratchpad/tatalet/'; root='/tmp/claude-0/s/621075083535/scratchpad/corpus/'
W='{http://schemas.openxmlformats.org/wordprocessingml/2006/main}'; MC='{http://schemas.openxmlformats.org/markup-compatibility/2006}'
def app(z):
    try: t=z.read('docProps/app.xml').decode('utf8','replace')
    except KeyError: return {}
    return {k:int(m.group(1)) for k in('Pages','Words','Characters','CharactersWithSpaces','Lines','Paragraphs','TotalTime') if (m:=re.search('<(?:\\w+:)?%s>(\\d+)<'%k,t))}
def job(p):
    try:
        z=zipfile.ZipFile(root+p); a=app(z); r=ET.fromstring(z.read('word/document.xml')); out=[]; fields=[]; stack=[]
        def walk(e):
            t=e.tag
            if t in(MC+'Fallback',W+'txbxContent',W+'delText',W+'pPr',W+'rPr'): return
            if t==W+'fldChar':
                k=e.get(W+'fldCharType')
                if k=='begin': stack.append(['','',0])
                elif k=='separate' and stack: stack[-1][2]=1
                elif k=='end' and stack: f=stack.pop(); fields.append((f[0].strip(),f[1].strip())); 
                if k=='end' and stack and stack[-1][2]: stack[-1][1]+=f[1] if 'f' in dir() else ''
                return
            if t==W+'instrText':
                if stack: stack[-1][0]+=e.text or ''
                return
            if t==W+'fldSimple':
                tx=''.join(x.text or '' for x in e.iter(W+'t')); fields.append(((e.get(W+'instr') or '').strip(),tx.strip()))
            if t==W+'t': 
                out.append(e.text or '')
                if stack and stack[-1][2]: stack[-1][1]+=e.text or ''
                return
            if t in(W+'tab',W+'br',W+'cr'): out.append(' '); return
            for c in e: walk(c)
            if t==W+'p': out.append('\n')
        walk(r); s=''.join(out); cjk=len(re.findall('[\u3040-\u30ff\u3400-\u9fff\uac00-\ud7af]',s))
        np=[]
        for n in z.namelist():
            if re.match(r'word/(document|header\d*|footer\d*)\.xml$',n):
                x=z.read(n).decode('utf8','replace')
                for m in re.finditer(r'NUMPAGES.*?(?:separate"\s*/>)(.*?)fldCharType="end"',x,re.S):
                    v=''.join(re.findall(r'<w:t[ >][^<]*?>?([^<]*)</w:t>',m.group(1))); v=re.sub(r'\D','',v)
                    if v: np.append(int(v))
        return {'p':p,'app':a,'w':len(s.split()),'c':len(re.sub(r'\s','',s)),'cjk':cjk,'np':np,'f':[f for f in fields if re.match(r'\s*(PAGEREF|TOC)\b',f[0])],'del':'<w:ins ' in z.read('word/document.xml').decode('utf8','replace')}
    except Exception as e: return {'p':p,'err':repr(e)[:80]}
if __name__=='__main__':
    pool=json.load(open(b+'pool.json'))
    with Pool(3) as q: R=q.map(job,pool,chunksize=20)
    json.dump(R,open(b+'words.json','w')); er=[r for r in R if 'err' in r]; R=[r for r in R if 'err' not in r]; print(len(R),'err',len(er),er[:1])
    def cmp(k,f,Q):
        a=[(r['app'][k],r[f]) for r in Q if r['app'].get(k,0)>=20]; n=len(a); ex=sum(x==y for x,y in a); w=sum(abs(x-y)<=.02*x for x,y in a); w5=sum(abs(x-y)<=.05*x for x,y in a); print(k,'n',n,'sama %.1f%% <=2%%: %.1f%% <=5%%: %.1f%%'%(100*ex/n,100*w/n,100*w5/n))
    Q=[r for r in R if r['cjk']<20]; cmp('Words','w',Q); cmp('Characters','c',Q)
    N=[(r['app']['Pages'],x) for r in R for x in set(r['np'])]; print('NUMPAGES cache dok',len(set(r['p'] for r in R if r['np'])),'pasangan',len(N),'= Pages',sum(x==y for x,y in N))
    print('dok dgn PAGEREF',sum(any(f[0].startswith('PAGEREF') for f in r['f']) for r in R),'TOC',sum(any(f[0].startswith('TOC') for f in r['f']) for r in R))
