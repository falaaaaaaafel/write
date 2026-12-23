"""Konversi daftar docx -> pdf dgn LibreOffice tanpa jaringan. usage: convert.py list.json outdir"""
import sys,os,json,subprocess,hashlib,shutil,time,re
from multiprocessing import Pool,current_process
root='/tmp/claude-0/s/621075083535/scratchpad/corpus'; out=sys.argv[2]
def one(rel):
    h=hashlib.sha256(rel.encode()).hexdigest()[:16]; od=os.path.join(out,h); pdf=os.path.join(od,'in.pdf')
    if not os.path.exists(pdf) and not os.path.exists(os.path.join(od,'fail')):
        os.makedirs(od,exist_ok=True); src=os.path.join(od,'in.docx'); shutil.copyfile(os.path.join(root,rel),src)
        prof='/tmp/claude-0/s/621075083535/scratchpad/tatalet/prof3/%s'%current_process().name
        env={k:v for k,v in os.environ.items() if 'proxy' not in k.lower()}; env['HOME']=prof; env['FONTCONFIG_FILE']='/tmp/claude-0/s/621075083535/scratchpad/tatalet/fc-cf2.conf'; os.makedirs(prof,exist_ok=True)
        try: subprocess.run(['unshare','-n','soffice','-env:UserInstallation=file://'+prof+'/lo','--headless','--norestore','--convert-to','pdf','--outdir',od,src],capture_output=True,timeout=150,env=env)
        except subprocess.TimeoutExpired:
            subprocess.run(['pkill','-9','-f',prof+'/lo'])
        os.path.exists(src) and os.remove(src)
        if not os.path.exists(pdf): open(os.path.join(od,'fail'),'w').close()
    n=None
    if os.path.exists(pdf):
        o=subprocess.run(['pdfinfo',pdf],capture_output=True,text=True,errors='replace').stdout; m=re.search(r'^Pages:\s+(\d+)',o,re.M); n=int(m.group(1)) if m else None
    return rel,h,n
if __name__=='__main__':
    L=json.load(open(sys.argv[1])); os.makedirs(out,exist_ok=True); t=time.time()
    with Pool(4) as p: R=[]; 
    with Pool(4) as p:
        for i,x in enumerate(p.imap_unordered(one,L)):
            R.append(x)
            if i%50==0: print(i,round(time.time()-t),flush=True)
    json.dump({r:{'h':h,'lo':n} for r,h,n in R},open(sys.argv[1].replace('.json','.cf2.json'),'w')); print('done',len(R),round(time.time()-t))
