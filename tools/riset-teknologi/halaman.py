import zipfile,re,glob,subprocess,os,sys,csv,time
R='/tmp/claude-0/s/621075083535/scratchpad'; S=R+'/stack-check'; mesin=sys.argv[1]; O=S+'/out-'+mesin; os.makedirs(O,exist_ok=True)
def pdfhal(p):
    r=subprocess.run(['pdfinfo',p],capture_output=True,text=True); m=re.search(r'Pages:\s+(\d+)',r.stdout); return int(m[1]) if m else None
out=[]
for f in sorted(glob.glob(R+'/src/apache_poi/test-data/document/*.docx')):
    try:
        x=zipfile.ZipFile(f).read('docProps/app.xml').decode('utf8','ignore'); a=re.search('<Application>(.*?)<',x); p=re.search(r'<Pages>(\d+)<',x)
        if not(a and 'Microsoft Office Word' in a[1] and p): continue
    except Exception: continue
    n=os.path.basename(f); w=int(p[1]); t=time.time(); hal=None; ket=''
    try:
        if mesin=='rdocx':
            r=subprocess.run([S+'/hal-rdocx/target/release/hal-rdocx',f],capture_output=True,text=True,timeout=120); L=(r.stdout.strip().splitlines() or [''])[-1]; c=L.split('\t'); hal=int(c[0]) if c[0].isdigit() else None; ket=L if hal is None else c[2]+'ms'; ket=ket or r.stderr[-150:]
        elif mesin=='ooxml':
            q=O+'/'+n+'.pdf'; r=subprocess.run([S+'/hal-ooxml/target/release/hal-ooxml',f,q],capture_output=True,text=True,timeout=120); L=(r.stdout.strip().splitlines() or [''])[-1]; hal=pdfhal(q) if L.startswith('PDF') else None; ket=L[-60:] or r.stderr[-150:]
        elif mesin=='wordcraft':
            r=subprocess.run([S+'/wc-target/release/wordcraft-cli','info',f],capture_output=True,text=True,timeout=120); m=re.search(r'"pages"\s*:\s*(\d+)',r.stdout); hal=int(m[1]) if m else None; ket='' if m else (r.stdout+r.stderr)[-150:]
        elif mesin=='lo':
            subprocess.run(['soffice','--headless','--convert-to','pdf','--outdir',O,f],capture_output=True,timeout=120); hal=pdfhal(O+'/'+n[:-5]+'.pdf')
    except subprocess.TimeoutExpired: ket='waktu habis'
    out.append((n,w,hal,round(time.time()-t,2),ket.replace('\n',' ')))
csv.writer(open(S+f'/hal-{mesin}.tsv','w'),delimiter='\t').writerows(out)
ok=[o for o in out if o[2]]; sama=[o for o in ok if o[1]==o[2]]; b=[o for o in out if o[1]>1]; bs=[o for o in b if o[1]==o[2]]
print(mesin,'berkas',len(out),'terbaca',len(ok),'halaman sama dgn Word',len(sama),'| multihalaman',len(b),'sama',len(bs),'| detik',round(sum(o[3] for o in out),1))
for o in out:
    if o[1]!=o[2]: print('  ',o)
