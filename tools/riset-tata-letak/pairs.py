import subprocess,os,re,json
from multiprocessing import Pool
root='/tmp/claude-0/s/621075083535/scratchpad/corpus/sverrejb__docxide-pdf/tests/fixtures'
def one(d):
    p=os.path.join(d,'reference.pdf'); 
    if not (os.path.exists(p) and os.path.exists(os.path.join(d,'input.docx'))): return None
    o=subprocess.run(['pdfinfo',p],capture_output=True,text=True,errors='replace').stdout
    m=re.search(r'^Pages:\s+(\d+)',o,re.M); pr=re.search(r'^Producer:\s*(.*)$',o,re.M); cr=re.search(r'^Creator:\s*(.*)$',o,re.M); dt=re.search(r'^CreationDate:\s*(.*)$',o,re.M)
    f=subprocess.run(['pdffonts',p],capture_output=True,text=True,errors='replace').stdout.splitlines()[2:]
    return {'case':os.path.relpath(d,root),'pages':int(m.group(1)) if m else None,'producer':pr and pr.group(1),'creator':cr and cr.group(1),'date':dt and dt.group(1),'fonts':sorted({re.sub(r'^[A-Z]{6}\+','',l.split()[0]) for l in f if l.strip()})}
ds=[dp for dp,dn,fn in os.walk(root) if 'reference.pdf' in fn]
with Pool(4) as p: R=[r for r in p.map(one,ds) if r]
json.dump(R,open('/tmp/claude-0/s/621075083535/scratchpad/tatalet/pairs.json','w'))
import collections
print(len(R),collections.Counter((r['producer'],r['creator']) for r in R).most_common(20))
print(collections.Counter(r['case'].split('/')[0] for r in R)); print(sum(r['pages'] or 0 for r in R),collections.Counter(r['pages'] for r in R).most_common(15))
