#!/bin/bash
# usage: clone.sh owner/repo ... ; blobless, no checkout; prints docx stats
cd /tmp/claude-0/s/621075083535/scratchpad/corpus
for r in "$@"; do d=${r/\//__}
 [ -d "$d" ] || GIT_TERMINAL_PROMPT=0 timeout 170 git clone -q --depth 1 --filter=blob:none --no-checkout "https://github.com/$r" "$d" >/dev/null 2>&1
 if [ -d "$d/.git" ]; then
  git -C "$d" ls-tree -r -z --name-only HEAD | tr '\0' '\n' > "$d/.git/files.txt"
  python3 -I - "$d/.git/files.txt" "$r" <<'P'
import sys
f=[l.rstrip('\n') for l in open(sys.argv[1],errors='replace')]
dx=[x for x in f if x.lower().endswith(('.docx','.docm','.dotx'))]
pdf={x.lower().rsplit('.',1)[0] for x in f if x.lower().endswith('.pdf')}
pdfb={x.rsplit('/',1)[-1] for x in pdf}
pr=[x for x in dx if x.lower().rsplit('.',1)[0] in pdf]
prb=[x for x in dx if x.lower().rsplit('.',1)[0].rsplit('/',1)[-1] in pdfb]
lic=[x for x in f if '/' not in x and x.lower().startswith(('license','copying','licence','notice'))]
print(sys.argv[2],'files',len(f),'docx',len(dx),'pair',len(pr),'pair_basename',len(prb),'lic',lic[:3])
P
 else echo "$r FAIL"; fi; done
