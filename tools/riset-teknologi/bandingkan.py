import zipfile,sys,collections,csv
from xml.etree import ElementTree as ET
src,log=sys.argv[1],sys.argv[2]
def bag(p):
    z=zipfile.ZipFile(p);c=collections.Counter();parts=set(z.namelist())
    for n in parts:
        if n.startswith('word/') and n.endswith('.xml'):
            try:r=ET.fromstring(z.read(n))
            except Exception:continue
            for e in r.iter():
                c[e.tag]+=1
                for k in e.attrib:c[(e.tag,k)]+=1
    return c,parts
rows=[l.rstrip('\n').split('\t') for l in open(log)]
K=['rdocx','ooxmlsdk','docxrs','docxrust'];R={k:[0,0,0,0] for k in K};T={k:collections.Counter() for k in K};fail=collections.defaultdict(list)
base=0
for r in rows:
    n=r[0]
    try:a,pa=bag(f'{src}/{n}')
    except Exception:continue
    base+=1
    for i,k in enumerate(K):
        if r[i+1]!='ok': fail[k].append((n,r[i+1]));continue
        try:b,pb=bag(f'out/{k}/{n}')
        except Exception as e: fail[k].append((n,'berkas rusak'));continue
        R[k][0]+=1;lost=a-b
        if not lost:R[k][1]+=1
        if not(pa-pb):R[k][2]+=1
        R[k][3]+=sum(lost.values())
        for t,v in lost.items():T[k][t if isinstance(t,str) else t[0]+' @'+t[1]]+=v
print('berkas terbaca:',base)
for k in K:
    print(f'{k}: simpan ok {R[k][0]}/{base}; tanpa kehilangan elemen/atribut {R[k][1]}; semua part utuh {R[k][2]}; jumlah elemen+atribut hilang {R[k][3]}')
    print('   gagal:',len(fail[k]),fail[k][:4]);print('   terbanyak hilang:',[(t.replace('{http://schemas.openxmlformats.org/wordprocessingml/2006/main}','w:')[-70:],v) for t,v in T[k].most_common(5)])
