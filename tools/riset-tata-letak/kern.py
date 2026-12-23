import json,zipfile,re,collections
R='/tmp/claude-0/s/621075083535/scratchpad/corpus/'; L=json.load(open('pool.json')); C=collections.Counter(); K=collections.Counter()
for r in L:
    try: s=zipfile.ZipFile(R+r).read('word/styles.xml').decode('utf8','replace')
    except Exception: C['nostyles']+=1; continue
    C['n']+=1
    m=re.search(r'<w:docDefaults>.*?</w:docDefaults>',s,re.S); d=m.group(0) if m else ''
    k=re.search(r'<w:kern w:val="(\d+)"',d); a='minorHAnsi' in d
    if k: C['kern']+=1; K[k.group(1)]+=1
    if 'w14:ligatures' in d: C['lig']+=1
    if re.search(r'<w:sz w:val="24"',d) and k: C['sz24+kern']+=1
    if not d: C['nodd']+=1
print(C,K)
