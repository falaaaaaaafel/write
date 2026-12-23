import re,sys
L=open('/tmp/claude-0/s/621075083535/scratchpad/tatalet/spec/oi.txt',errors='replace').read().replace('\f','\n').split('\n')
H=[(i,l) for i,l in enumerate(L) if i>4000 and re.match(r'\s{0,8}2\.1\.\d+\s+Part [14] Section [\d.]+',l) and '....' not in l]
S={}
for k,(i,l) in enumerate(H):
    m=re.search(r'(2\.1\.\d+)\s+Part ([14]) Section ([\d.]+?),?\s',l+' '); 
    e=H[k+1][0] if k+1<len(H) else i+80
    t=' '.join(x.strip() for x in L[i:e] if x.strip() and not re.search(r'^\s*\[MS-OI29500\] - v|Copyright ©|^Release: |^\s*\d+ / \d+|Office Implementation Information for ISO|^\s*\d+$',x))
    S.setdefault('P'+m.group(2)+' '+m.group(3).rstrip('.'),[]).append((m.group(1),t))
mx=int(sys.argv[1])
for q in sys.argv[2:]:
    for key in S:
        if re.fullmatch(q,key.split()[1]) :
            for n,t in S[key]: print('['+n+' | '+key+'] '+t[:mx]+'\n')
