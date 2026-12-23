"""sec.py file 17.3.1.33 [maxlines] : cetak isi bagian (melewati daftar isi)"""
import sys,re
f,s=sys.argv[1:3]; mx=int(sys.argv[3]) if len(sys.argv)>3 else 90
L=open('/tmp/claude-0/s/621075083535/scratchpad/tatalet/spec/'+f+'.txt',errors='replace').read().replace('\f','\n').split('\n')
hs=[i for i,l in enumerate(L) if re.match(r'\s{0,6}'+re.escape(s)+r'\s+\S',l) and '....' not in l]
if not hs: print('TIDAK ADA',s); sys.exit()
i=hs[-1] if len(hs)>1 and f=='p1' else hs[0]
out=0
for j in range(i,len(L)):
    l=L[j]
    if j>i and re.match(r'\s{0,3}\d+(\.\d+){2,}\s+[A-Za-z]',l) and '....' not in l: break
    if l.strip() and not re.search(r'ECMA-376 Part 1$|©|^\s*\d+$|Release:|v2015',l.strip()): 
        print(re.sub(r'\s{3,}','  ',l)); out+=1
        if out>=mx: print('...'); break
