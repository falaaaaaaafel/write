#!/bin/bash
cd "/tmp/claude-0/s/621075083535/scratchpad/corpus/$1" || exit 1
git sparse-checkout init --no-cone >/dev/null 2>&1
printf '%s\n' '*.docx' '*.docm' '*.dotx' '*.DOCX' '/LICENSE*' '/COPYING*' '/NOTICE*' '/license*' > .git/info/sparse-checkout
timeout 500 git checkout -q HEAD >/dev/null 2>&1; echo "$1 rc=$? $(du -sm --exclude=.git . | cut -f1)MB git=$(du -sm .git | cut -f1)MB"
