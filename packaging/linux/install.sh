#!/bin/sh
# Installs Write for one user, or takes it away again.
#
# usage: ./install.sh            into ~/.local
#        ./install.sh --remove
#        PREFIX=/usr/local ./install.sh
set -eu
umask 022
here=$(cd "$(dirname "$0")" && pwd -P)
to=${PREFIX:-$HOME/.local}
case $to in /*) ;; *) to=$PWD/$to ;; esac
installed=$to/share/write-app/installed

# Only what this script put there. Documents, and what Write remembers, are somewhere else.
remove() {
    while IFS= read -r file; do rm -f "$to/$file"; done < "$installed"
    rm -f "$installed"
    find "$to/share/write-app" "$to/share/doc/write-app" -depth -type d -empty -delete 2> /dev/null || true
}

case ${1:-} in
--remove)
    [ -f "$installed" ] || { echo "Write is not installed in $to." >&2; exit 1; }
    remove
    echo "Write is gone from $to."
    ;;
'')
    # These mean something in a menu entry.
    case $to in
    *[\"\`\$\\%\&\|]*) echo "A folder with one of \" \` \$ \\ % & | in its name cannot be used: $to" >&2; exit 1 ;;
    esac
    if [ -d "$to" ] && [ "$(cd "$to" && pwd -P)" = "$here" ]; then
        echo "This is the folder that it is installed from: $here" >&2
        exit 1
    fi
    # What is there from another version goes first.
    [ ! -f "$installed" ] || remove
    mkdir -p "$to/share/write-app"
    (cd "$here" && find bin share -type f | sort) > "$installed"
    # File by file, so that folders that are already there stay as they are.
    while IFS= read -r file; do
        case $file in bin/*) mode=755 ;; *) mode=644 ;; esac
        install -Dm$mode "$here/$file" "$to/$file"
    done < "$installed"
    # The menu does not always look for programs in the same places as a terminal does.
    sed -i "s|^Exec=write-app|Exec=\"$to/bin/write-app\"|" "$to/share/applications/write-app.desktop"
    echo "Write is in $to/bin/write-app, and in the menu."
    ;;
*)
    sed -n '2,6s/^# \{0,1\}//p' "$0"
    exit 2
    ;;
esac

# Desktops that keep lists of what there is.
if command -v update-desktop-database > /dev/null; then
    update-desktop-database -q "$to/share/applications" 2> /dev/null || true
fi
icons=$to/share/icons/hicolor
if [ -f "$icons/icon-theme.cache" ] && command -v gtk-update-icon-cache > /dev/null; then
    gtk-update-icon-cache -q -t "$icons" 2> /dev/null || true
fi
