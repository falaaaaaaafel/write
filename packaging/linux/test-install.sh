#!/bin/bash
# Tests install.sh with a small imitation of the archive, in folders of its own. Says nothing when all is well.
set -uo pipefail
script=$(realpath "$(dirname "$0")/install.sh")
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
bad=0
# Runs a test in an empty folder, with a home and an unpacked archive.
try() {
    local folder=$work/$1
    mkdir -p "$folder/home" "$folder/archive/bin" "$folder/archive/share/"{applications,write-app/fonts,doc/write-app}
    cd "$folder" || exit 1
    echo program > archive/bin/write-app
    printf 'Name=Write\nExec=write-app %%F\n' > archive/share/applications/write-app.desktop
    touch archive/share/write-app/fonts/Inter.ttf archive/share/doc/write-app/LICENSE
    cp "$script" archive/
    chmod 755 archive/install.sh archive/bin/write-app
    # Not as a condition, where `set -e` would do nothing.
    (HOME=$folder/home; unset PREFIX; set -ex; "$1") > log 2>&1
    [ $? = 0 ] || { echo "FAILED: $1"; tail -5 log; bad=1; }
}
menu() { sed -n 's/^Exec=//p' "$1/share/applications/write-app.desktop"; }

goes_in_and_out() {
    archive/install.sh
    [ "$(stat -c %a home/.local/bin/write-app)" = 755 ]
    [ "$(menu home/.local)" = "\"$HOME/.local/bin/write-app\" %F" ]
    echo mine > home/.local/share/applications/other.desktop
    archive/install.sh --remove
    [ -f home/.local/share/applications/other.desktop ]
    [ -z "$(find home -name '*write-app*' -o -name '*.ttf')" ]
}
can_be_run_again_in_any_way() {
    archive/install.sh
    (cd archive && sh install.sh)
    # What an older version had and this one does not goes away.
    rm archive/share/write-app/fonts/Inter.ttf
    sh archive/install.sh
    [ ! -e home/.local/share/write-app/fonts/Inter.ttf ]
}
leaves_folders_as_they_are() {
    mkdir -p home/.local elsewhere/bin
    mkdir -m 700 home/.local/share
    ln -s "$PWD/elsewhere/bin" home/.local/bin
    touch elsewhere/bin/mine
    archive/install.sh
    [ -L home/.local/bin ] && [ -x elsewhere/bin/write-app ]
    [ "$(stat -c %a home/.local/share)" = 700 ]
    archive/install.sh --remove
    [ "$(ls elsewhere/bin)" = mine ]
}
can_be_read_by_everyone() {
    chmod -R go= archive
    umask 077
    PREFIX=$PWD/shared archive/install.sh
    [ "$(stat -c %a shared/bin)" = 755 ] && [ "$(stat -c %a shared/share/write-app/fonts/Inter.ttf)" = 644 ]
}
takes_a_folder_with_a_space_or_a_relative_one() {
    PREFIX="some where" archive/install.sh
    [ "$(menu "some where")" = "\"$PWD/some where/bin/write-app\" %F" ]
    PREFIX="some where" archive/install.sh --remove
    [ -z "$(find "some where" -type f)" ]
}
refuses_what_cannot_work() {
    for name in 'a&b' 'a|b' 'a"b' 'a$b' 'a%b' 'a\b'; do
        ! PREFIX=$PWD/$name archive/install.sh || return 1
        [ ! -e "$name" ] || return 1
    done
    # The archive itself.
    ! (cd archive && PREFIX=. ./install.sh) || return 1
    [ -f archive/bin/write-app ]
    ! archive/install.sh --remove || return 1
    ! archive/install.sh --help || return 1
}

try goes_in_and_out
try can_be_run_again_in_any_way
try leaves_folders_as_they_are
try can_be_read_by_everyone
try takes_a_folder_with_a_space_or_a_relative_one
try refuses_what_cannot_work
exit $bad
