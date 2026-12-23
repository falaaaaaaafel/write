"""LibreOffice vs PDF Word desktop (Mac) utk probe dolanmiu/docx. usage: dolan.py list|cmp"""
import sys,os,json,subprocess,re,collections
B='/tmp/claude-0/s/621075083535/scratchpad/tatalet/dolan/'
def pg(p):
    o=subprocess.run(['pdfinfo',p],capture_output=True,text=True,errors='replace').stdout
    m=re.search(r'^Pages:\s+(\d+)',o,re.M); q=re.search(r'^Producer:\s+(.*)',o,re.M); return (int(m.group(1)) if m else None,q.group(1).strip() if q else '')
P=[]
for d,_,F in os.walk(B):
    for f in sorted(F):
        if f.endswith('.docx'):
            s=os.path.join(d,f)[:-5]
            for e in ('.pdf','.word.pdf'):
                if os.path.exists(s+e): P.append((os.path.relpath(s+'.docx',B),s+e)); break
if sys.argv[1]=='list': json.dump([a for a,_ in P],open('dolan.json','w')); print(len(P),collections.Counter(re.sub(r'[\d.]+.*','',pg(b)[1])for _,b in P)); print(sum(pg(b)[0] for _,b in P))
else:
    L=json.load(open('dolan.lo.json')); n=eq=o1=0; bad=[]
    for a,b in P:
        w=pg(b)[0]; l=L[a]['lo']; n+=1; eq+=w==l; o1+=l is not None and abs(w-l)<=1
        if w!=l: bad.append((a.split('/')[-1],w,l))
    print(n,eq,round(100*eq/n,1),o1,round(100*o1/n,1)); print(bad[:70])
