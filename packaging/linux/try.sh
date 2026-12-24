#!/bin/bash
# Installs the packages in a clean Ubuntu and works with Write there: opens a document, types, saves.
#
# usage: packaging/linux/try.sh [folder with the packages] [folder for pictures]     needs docker
#        TRY_IMAGE=ubuntu:22.04 TRY_OPENGL=1 packaging/linux/try.sh                  in an older one
#
# Without a graphics card GPUI 0.3.0 draws nothing with the Vulkan of Mesa 23.2, which is what Ubuntu 22.04 has.
set -euo pipefail
packages=${1:+$(realpath "$1")}
pictures=${2:+$(realpath -m "$2")}
cd "$(dirname "$0")/../.."
packages=${packages:-$PWD/target/packages}
pictures=${pictures:-$packages/pictures}
mkdir -p "$pictures"
# What a shell needs to get out, where there is only one way.
through=()
for v in HTTPS_PROXY HTTP_PROXY NO_PROXY https_proxy http_proxy no_proxy; do [ -z "${!v:-}" ] || through+=(-e "$v"); done
# Vulkan finds no drivers then, and OpenGL is what is left.
[ -z "${TRY_OPENGL:-}" ] || through+=(-e VK_ICD_FILENAMES=/none)
docker run --rm -i --network "${TRY_NETWORK:-bridge}" "${through[@]}" \
    -v "$packages:/packages:ro" -v "$PWD/samples:/samples:ro" -v "$pictures:/pictures" \
    "${TRY_IMAGE:-ubuntu:24.04}" bash -s <<'INSIDE'
set -euo pipefail
say() { printf '\n== %s\n' "$*"; }
export DEBIAN_FRONTEND=noninteractive
say "Installing the .deb"
apt-get update -qq
apt-get install -y -qq /packages/write-app_*.deb > /tmp/log 2>&1 || { tail -20 /tmp/log; exit 1; }
# Everything that the program loads by itself has to be there without anything else.
for lib in libvulkan.so.1 libEGL.so.1 libwayland-client.so.0 libwayland-egl.so.1; do
    ldconfig -p > /tmp/libraries
    grep -q "$lib" /tmp/libraries || { echo "$lib is missing"; exit 1; }
done
write-app --version
apt-get install -y -qq xvfb xdotool x11-utils imagemagick python3 desktop-file-utils appstream openbox dbus-x11 > /tmp/log 2>&1 || { tail -20 /tmp/log; exit 1; }
desktop-file-validate /usr/share/applications/write-app.desktop
appstreamcli validate --no-net /usr/share/metainfo/io.github.falaaaaaaafel.write.metainfo.xml

# Opens a copy of the sample, types at its start and saves it.
cat > /tmp/work.sh <<'WORK'
set -euo pipefail
name=$1 program=$2
cp /samples/coastal-restoration-handbook.docx "$HOME/$name.docx"
rm -f "$HOME/display"
# Any display that is free, as containers on the network of the computer share them.
Xvfb -displayfd 3 -screen 0 1440x900x24 3> "$HOME/display" > /dev/null 2>&1 & server=$!
trap 'kill $server' EXIT
until [ -s "$HOME/display" ]; do sleep 0.2; done
export DISPLAY=:$(cat "$HOME/display") LIBGL_ALWAYS_SOFTWARE=1
openbox > /dev/null 2>&1 &
# While it starts it can lose a window that comes up. On a desktop it is always there first.
until xprop -root _NET_SUPPORTING_WM_CHECK 2> /dev/null | grep -q "window id"; do sleep 0.2; done
"$program" "$HOME/$name.docx" 2> "$HOME/$name.err" & app=$!
for _ in $(seq 240); do
    window=$(xdotool search --onlyvisible --name "$name" 2>/dev/null | tail -1) && [ -n "$window" ] && break
    kill -0 $app || { cat "$HOME/$name.err"; exit 1; }
    sleep 0.5
done
[ -n "${window:-}" ] || { echo "no window came up"; cat "$HOME/$name.err"; exit 1; }
sleep 4
xdotool windowactivate --sync "$window"
xdotool key ctrl+Home
xdotool type --delay 60 "Installed "
sleep 1
import -window root "$HOME/$name.png"
# A window can take what is typed and show nothing.
light=$(convert "$HOME/$name.png" -colorspace gray -format '%[fx:mean > 0.5]' info:)
[ "$light" = 1 ] || { echo "$name: the window stays dark"; exit 1; }
xdotool key ctrl+s
sleep 2
kill -0 $app
python3 - "$HOME/$name.docx" <<'PY'
import sys, zipfile
text = zipfile.ZipFile(sys.argv[1]).read("word/document.xml").decode()
assert "Installed" in text, "what was typed is not in the file"
PY
kill $app
echo "$name: opened, typed and saved"
WORK
useradd -m reader
run() {
    local worked=0
    runuser -u reader -- env HOME=/home/reader bash /tmp/work.sh "$@" || worked=$?
    cp "/home/reader/$1.png" /pictures/ || true
    return $worked
}
say "Working with the .deb"
run deb /usr/bin/write-app
apt-get remove -y -qq write-app > /dev/null 2>&1
for left in /usr/share/write-app /usr/bin/write-app; do
    [ ! -e $left ] || { echo "$left is still there"; exit 1; }
done

say "Installing the archive for one user"
runuser -u reader -- env HOME=/home/reader bash -euc '
    cd ~ && tar xf /packages/write-app-*.tar.gz
    write-app-*/install.sh && write-app-*/install.sh
    grep "^Exec=\"$HOME/.local/bin/write-app\" %F" ~/.local/share/applications/write-app.desktop'
run archive /home/reader/.local/bin/write-app
runuser -u reader -- env HOME=/home/reader bash -euc '
    ~/write-app-*/install.sh --remove
    left=$(find ~/.local -name "*write-app*" -not -path "*/state/*"); [ -z "$left" ] || { echo "left behind: $left"; exit 1; }'

# An older Ubuntu does not have what makes them.
apt-cache show makepkg > /dev/null 2>&1 || { say "Everything works"; exit; }
say "Making the package for Arch"
apt-get install -y -qq makepkg pacman-package-manager libarchive-tools fakeroot zstd binutils > /tmp/log 2>&1 || { tail -20 /tmp/log; exit 1; }
install -d -o reader /tmp/arch
cp /packages/PKGBUILD /packages/write-app-*.tar.gz /tmp/arch/
chown -R reader /tmp/arch
runuser -u reader -- env HOME=/home/reader bash -euc 'cd /tmp/arch && makepkg --nodeps --log 2>&1 | tail -4; ls -l *.pkg.tar*'
mkdir -p /tmp/root/var/lib/pacman
pacman --root /tmp/root --noconfirm --nodeps --nodeps -U /tmp/arch/*.pkg.tar.* 2>&1 | tail -3
run arch /tmp/root/usr/bin/write-app
say "Everything works"
INSIDE
