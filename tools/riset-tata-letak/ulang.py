"""ulang.py : seberapa besar 'PDF Word online' berbeda dari jejak Word desktop; dan pembuat PDF pasangan di repo lain"""
import json,subprocess,glob,collections,os
b='/tmp/claude-0/s/621075083535/scratchpad/tatalet/'; root='/tmp/claude-0/s/621075083535/scratchpad/corpus/'
P=json.load(open(b+'pairs.json')); print(collections.Counter((p.get('creator'),p.get('producer')) for p in P if p['case'].startswith('scraped')).most_common(6))
for r in('dolanmiu__docx','EvotecIT__OfficeIMO','plutext__docx4j','jandira-tech__neurotic_docx_bench','jandira-tech__jubarte','JSv4__Docxodus','apache__poi'):
    c=collections.Counter(); n=0
    for d in glob.glob(root+r+'/**/*.docx',recursive=True):
        f=d[:-5]+'.pdf'
        if os.path.exists(f):
            n+=1; o=subprocess.run(['pdfinfo',f],capture_output=True,text=True,errors='replace').stdout; g={l.split(':',1)[0]:l.split(':',1)[1].strip() for l in o.split('\n') if ':' in l}; c[(g.get('Creator'),g.get('Producer'))]+=1
    print(r,n,c.most_common(3))
