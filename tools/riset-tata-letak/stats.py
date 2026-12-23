import sys,os,zipfile,hashlib,re,json
from multiprocessing import Pool
root='/tmp/claude-0/s/621075083535/scratchpad/corpus'
def g(x,p):
    m=re.search(p,x,re.S); return m.group(1) if m else None
def one(p):
    r={'path':os.path.relpath(p,root)}; r['repo']=r['path'].split('/')[0]
    try:
        b=open(p,'rb').read(); r['sha']=hashlib.sha256(b).hexdigest(); r['size']=len(b)
        z=zipfile.ZipFile(p); names=z.namelist(); r['nparts']=len(names)
        def rd(n,lim=60_000_000):
            for m in names:
                if m.lower().lstrip('/').replace('\\','/')==n:
                    if z.getinfo(m).file_size>lim: raise ValueError('big')
                    return z.read(m).decode('utf-8','replace')
            return ''
        a=rd('docprops/app.xml'); c=rd('docprops/core.xml'); s=rd('word/settings.xml'); d=rd('word/document.xml')
        r['hasapp']=bool(a); r['app']=g(a,r'<(?:\w+:)?Application>([^<]*)'); r['appver']=g(a,r'<(?:\w+:)?AppVersion>([^<]*)')
        for k in ('Pages','Words','Characters','Lines','Paragraphs','TotalTime','CharactersWithSpaces'):
            v=g(a,r'<(?:\w+:)?%s>([^<]*)'%k); r[k]=int(v) if v and v.strip().lstrip('-').isdigit() else None
        r['pydocx']='python-docx' in c
        r['rev']=g(c,r'<cp:revision>([^<]*)'); r['modified']=g(c,r'<dcterms:modified[^>]*>([^<]*)')
        r['lrpb']=len(re.findall(r'<w:lastRenderedPageBreak\b',d)); r['doclen']=len(d)
        r['brpage']=len(re.findall(r'<w:br\b[^>]*w:type="page"',d)); r['sect']=len(re.findall(r'<w:sectPr\b',d))
        r['pbb']=len(re.findall(r'<w:pageBreakBefore\b',d))
        r['compat']=g(s,r'w:name="compatibilityMode"[^>]*w:val="(\d+)"') or g(s,r'w:val="(\d+)"[^>]*w:name="compatibilityMode"')
        r['hassettings']=bool(s)
        r['txt']=len(re.findall(r'<w:t[ >]',d)); r['tbl']=len(re.findall(r'<w:tbl>',d)); r['paras']=len(re.findall(r'<w:p[ >]',d))
        r['trk']=len(re.findall(r'<w:(?:ins|del|moveFrom|moveTo) ',d)); r['fldtoc']=len(re.findall(r'<w:instrText[^>]*>[^<]*\bTOC\b',d)); r['pageref']=len(re.findall(r'PAGEREF',d)); r['numpages']=0
        for n in names:
            if re.match(r'word/(header|footer)\d*\.xml',n): 
                r['numpages']+=len(re.findall(r'\b(NUMPAGES|SECTIONPAGES)\b',z.read(n).decode('utf-8','replace')))
        r['foot']=len(re.findall(r'<w:footnoteReference\b',d)); r['altc']=len(re.findall(r'<mc:AlternateContent',d)); r['math']=len(re.findall(r'<m:oMath[ >]',d))
        r['anchor']=len(re.findall(r'<wp:anchor\b',d)); r['ligrsid']=len(re.findall(r'w:rsidR="',d))
        f=set(re.findall(r'w:ascii="([^"]+)"',d+rd('word/styles.xml'))); th=rd('word/theme/theme1.xml')
        r['fonts']=sorted(f); r['minor']=g(th,r'<a:minorFont>\s*<a:latin typeface="([^"]*)"'); r['major']=g(th,r'<a:majorFont>\s*<a:latin typeface="([^"]*)"')
    except Exception as e: r['err']=type(e).__name__+':'+str(e)[:80]
    return r
if __name__=='__main__':
    fs=[os.path.join(dp,f) for dp,dn,fn in os.walk(root) if '/.git' not in dp for f in fn if f.lower().endswith(('.docx','.docm','.dotx')) and not f.startswith('~$')]
    with Pool(4) as p: res=p.map(one,fs,chunksize=20)
    json.dump(res,open(sys.argv[1],'w')); print(len(res))
