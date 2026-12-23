import json,subprocess,sys,os
out=sys.argv[1]; os.makedirs(out,exist_ok=True)
def api(p):
    r=subprocess.run(['curl','-s','-m','90','-L','https://api.github.com/'+p],capture_output=True,text=True)
    try: return json.loads(r.stdout)
    except Exception as e: return {'message':r.stdout[:200]}
for repo in sys.argv[2:]:
    fn=os.path.join(out,repo.replace('/','__')+'.json')
    m=api('repos/'+repo)
    if 'default_branch' not in m: print(repo,'ERR',m.get('message')); continue
    t=api(f"repos/{repo}/git/trees/{m['default_branch']}?recursive=1")
    tr=[(x['path'],x.get('size',0)) for x in t.get('tree',[]) if x['type']=='blob']
    dx=[x for x in tr if x[0].lower().endswith(('.docx','.docm','.dotx'))]
    pdf={x[0].lower().rsplit('.',1)[0] for x in tr if x[0].lower().endswith('.pdf')}
    pair=[x for x in dx if x[0].lower().rsplit('.',1)[0] in pdf]
    json.dump({'repo':repo,'branch':m['default_branch'],'lic':(m.get('license') or {}).get('spdx_id'),'trunc':t.get('truncated'),'docx':dx,'pairs':pair},open(fn,'w'))
    print(repo,(m.get('license') or {}).get('spdx_id'),'trunc' if t.get('truncated') else '','docx',len(dx),'MB',round(sum(x[1] for x in dx)/1e6,1),'pairs',len(pair))
