import json,sys,zipfile,re,collections
sys.path.insert(0,'/tmp/claude-0/s/621075083535/scratchpad/tatalet/scripts')
from base import b,wil
from brk import root
P=json.load(open(b+'pairs.json')); B=json.load(open(b+'C.cf2.json')); S={r['path']:r for r in json.load(open(b+'stats.json'))}; F={r['p']:r for r in json.load(open(b+'fine_cf2.json'))}
src=open(b+'scripts/cmp_cf2.py').read(); ns={}; exec(src[src.index('CFM='):src.index('def old')],ns)
X=[]
for p in P:
    k='sverrejb__docxide-pdf/tests/fixtures/'+p['case']+'/input.docx'
    if k not in B or not p['pages'] or p['pages']<2 or not ns['full'](p): continue
    z=zipfile.ZipFile(root+k); x=z.read('word/document.xml').decode('utf8','replace'); s=z.read('word/settings.xml').decode('utf8','replace') if 'word/settings.xml' in z.namelist() else ''; st=z.read('word/styles.xml').decode('utf8','replace') if 'word/styles.xml' in z.namelist() else ''
    f={'tabel':'<w:tbl>' in x,'tabel mengambang':'<w:tblpPr' in x,'gambar jangkar':'<wp:anchor' in x,'kotak teks':'txbxContent' in x,'catatan kaki':'<w:footnoteReference ' in x,'kolom>1':bool(re.search(r'<w:cols [^>]*w:num="[2-9]',x)),'bagian kontinu':'w:val="continuous"' in x,'rata kiri-kanan (both)':'<w:jc w:val="both"' in x+st,'compat 15':S[k]['compat'] in (15,'15'),'compat<=14':S[k]['compat'] not in (15,'15'),'autoHyphenation':'<w:autoHyphenation' in s and 'autoHyphenation w:val="0"' not in s and 'autoHyphenation w:val="false"' not in s,'docGrid lines':bool(re.search(r'<w:docGrid[^>]*w:type="(lines|linesAndChars)"',x)),'framePr':'<w:framePr' in x,'daftar isi':'TOC \\' in x,'perubahan terlacak':'<w:ins ' in x or '<w:del ' in x,'nested tabel':bool(re.search(r'<w:tc>(?:(?!</w:tc>).)*<w:tbl>',x,re.S)),'cantSplit':'<w:cantSplit' in x,'keepNext':'<w:keepNext' in x+st,'contextualSpacing':'<w:contextualSpacing' in x+st,'>=10 hal':p['pages']>=10}
    X.append((B[k]['lo']==p['pages'],f,k.split('/')[-2],p['pages'],B[k]['lo'],F[k]))
n=len(X); print('dok',n,'cocok',sum(x[0] for x in X))
for f in X[0][1]:
    a=[x for x in X if x[1][f]]; c=[x for x in X if not x[1][f]]
    if a: print('%-26s ada n=%3d cocok %.0f%% [%.0f-%.0f] | tanpa n=%3d cocok %.0f%% | baris identik ada %.0f%% tanpa %.0f%%'%(f,len(a),100*sum(x[0] for x in a)/len(a),*wil(sum(x[0] for x in a),len(a)),len(c),100*sum(x[0] for x in c)/max(1,len(c)),100*sum(x[5]['ls'] for x in a)/sum(x[5]['ln'] for x in a),100*sum(x[5]['ls'] for x in c)/max(1,sum(x[5]['ln'] for x in c))))
print([(x[2],x[3],x[4],[k for k,v in x[1].items() if v]) for x in X if not x[0]])
