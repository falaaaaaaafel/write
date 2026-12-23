"""widths.py : bandingkan lebar glyph yang tertanam di PDF buatan Word dengan font pengganti bebas"""
import sys,json,collections,glob,re
sys.path.insert(0,'/tmp/claude-0/s/621075083535/scratchpad/tatalet/pylib')
from fontTools.ttLib import TTFont
from pypdf import PdfReader
import logging; logging.disable(50)
b='/tmp/claude-0/s/621075083535/scratchpad/tatalet/'; fx='/tmp/claude-0/s/621075083535/scratchpad/corpus/sverrejb__docxide-pdf/tests/fixtures/'
W=collections.defaultdict(lambda:collections.defaultdict(collections.Counter)) # font->char->width counter
def tounicode(f):
    o=f.get('/ToUnicode'); m={}
    if o is None: return m
    s=o.get_object().get_data().decode('latin1')
    for blk in re.findall(r'beginbfchar(.*?)endbfchar',s,re.S):
        for a,u in re.findall(r'<([0-9A-Fa-f]+)>\s*<([0-9A-Fa-f]+)>',blk):
            if len(u)==4: m[int(a,16)]=chr(int(u,16))
    for blk in re.findall(r'beginbfrange(.*?)endbfrange',s,re.S):
        for a,z,u in re.findall(r'<([0-9A-Fa-f]+)>\s*<([0-9A-Fa-f]+)>\s*<([0-9A-Fa-f]+)>',blk):
            if len(u)==4:
                for i in range(int(a,16),min(int(z,16),int(a,16)+300)+1): m[i]=chr(int(u,16)+i-int(a,16))
        for a,z,l in re.findall(r'<([0-9A-Fa-f]+)>\s*<([0-9A-Fa-f]+)>\s*\[(.*?)\]',blk,re.S):
            for i,u in enumerate(re.findall(r'<([0-9A-Fa-f]+)>',l)):
                if len(u)==4: m[int(a,16)+i]=chr(int(u,16))
    return m
def scan(pdf):
    seen=set()
    for pg in PdfReader(pdf).pages[:40]:
        r=pg.get('/Resources'); r=r.get_object() if r else {}; F=r.get('/Font'); 
        if not F: continue
        for v in F.get_object().values():
            i=getattr(v,'idnum',id(v))
            if i in seen: continue
            seen.add(i); f=v.get_object(); n=str(f.get('/BaseFont','')).lstrip('/').split('+')[-1]; m=tounicode(f)
            if f.get('/Subtype')=='/Type0':
                d=f['/DescendantFonts'].get_object()[0].get_object(); a=d.get('/W'); w={}
                if a is None: continue
                a=a.get_object(); j=0
                while j<len(a):
                    c=int(a[j]); x=a[j+1].get_object() if hasattr(a[j+1],'get_object') else a[j+1]
                    if isinstance(x,list):
                        for k,q in enumerate(x): w[c+k]=float(q)
                        j+=2
                    else:
                        for k in range(c,int(x)+1): w[k]=float(a[j+2])
                        j+=3
                for g,q in w.items():
                    if g in m: W[n][m[g]][round(q,1)]+=1
            else:
                fc=int(f.get('/FirstChar',0)); ws=f.get('/Widths')
                if ws is None: continue
                enc=str(f.get('/Encoding',''))
                for k,q in enumerate(ws.get_object()):
                    ch=m.get(fc+k) or (bytes([fc+k]).decode('cp1252','ignore') if 32<=fc+k<256 and 'WinAnsi' in enc or not m and 32<=fc+k<127 else '')
                    if ch and float(q)>0: W[n][ch][round(float(q),1)]+=1
E1=0
for p in json.load(open(b+'pairs.json')):
    if not (set(p['fonts'])&{'Aptos','Aptos-Bold','Aptos-Italic','AptosDisplay','AptosDisplay-Bold','Calibri','Calibri-Bold','Calibri-Italic','Calibri-BoldItalic','Cambria','Cambria-Bold','Cambria-Italic','Georgia','Georgia-Bold','SegoeUI','SegoeUI-Bold','Verdana','Verdana-Bold','Tahoma','Tahoma-Bold','ArialNarrow','ArialNarrow-Bold','ComicSansMS'} or p['case'].startswith('scraped')): continue
    try: scan(fx+p['case']+'/reference.pdf')
    except Exception as e: E1+=1
print('pdf gagal',E1)
cf=b+'compatifont/fonts/'; sy='/usr/share/fonts/truetype/'
def ff(d,pat): 
    g=glob.glob(cf+d+'/files/*'+pat+'.ttf'); return g[0] if g else None
T=[('Calibri',sy+'crosextra/Carlito-Regular.ttf'),('Calibri-Bold',sy+'crosextra/Carlito-Bold.ttf'),('Calibri-Italic',sy+'crosextra/Carlito-Italic.ttf'),('Calibri',ff('celeborn-cf','Regular')),
('Cambria',sy+'crosextra/Caladea-Regular.ttf'),('Cambria-Bold',sy+'crosextra/Caladea-Bold.ttf'),('Cambria',ff('caladea-cf','Regular')),
('ArialMT',sy+'liberation/LiberationSans-Regular.ttf'),('Arial-BoldMT',sy+'liberation/LiberationSans-Bold.ttf'),('TimesNewRomanPSMT',sy+'liberation/LiberationSerif-Regular.ttf'),('TimesNewRomanPS-BoldMT',sy+'liberation/LiberationSerif-Bold.ttf'),('CourierNewPSMT',sy+'liberation/LiberationMono-Regular.ttf'),
('Aptos',ff('intos-cf','Regular')),('Aptos-Bold',ff('intos-cf','CF-Bold')),('Aptos-Italic',ff('intos-cf','CF-Italic')),('AptosDisplay',ff('intos-display-cf','Regular')),('Aptos',b+'compatifont/bases/intos-fef9315c14/Intos-Regular.ttf'),
('Georgia',ff('gelasio-cf','Regular')),('SegoeUI',ff('sindar-cf','Regular')),('Verdana',ff('varda-cf','Regular')),('Verdana',sy+'dejavu/DejaVuSans.ttf'),('Tahoma',ff('tulkas-cf','Regular')),('ArialNarrow',ff('arimo-narrow-cf','Regular')),('ComicSansMS',ff('comic-relief-cf','Regular'))]
def met(f):
    o=f['OS/2']; h=f['hhea']; u=f['head'].unitsPerEm; return 'win %.3f/%.3f hhea %.3f/%.3f/%.3f'%(o.usWinAscent/u,o.usWinDescent/u,h.ascent/u,h.descent/u,h.lineGap/u)
for n,p in T:
    if not p: print(n,'tidak ada'); continue
    f=TTFont(p); cm=f.getBestCmap(); u=f['head'].unitsPerEm; hm=f['hmtx']; ok=bad=mis=0; B=[]
    for ch,c in W[n].items():
        w=c.most_common(1)[0][0]
        if ch in '\u00ad\u200b' : continue
        if ord(ch) not in cm: mis+=1; continue
        x=hm[cm[ord(ch)]][0]*1000/u
        if abs(x-w)<=1.01: ok+=1
        else: bad+=1; B.append((ch,w,round(x,1)))
    print('%-22s vs %-28s karakter=%d sama(±1/1000em)=%d beda=%d tak ada=%d | %s %s'%(n,p.split('/')[-1],ok+bad+mis,ok,bad,mis,met(f),B[:5]))
