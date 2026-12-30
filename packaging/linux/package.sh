#!/bin/bash
# Builds Write and packs it for Linux: an archive for any distribution, a .deb and a package for Arch.
#
# usage: packaging/linux/package.sh [folder]     (target/packages without one)
#
# The .deb needs dpkg-deb. The package for Arch is made where it is wanted: its PKGBUILD goes with the archive.
set -euo pipefail
umask 022
out=${1:+$(realpath -m "$1")}
cd "$(dirname "$0")/../.."
out=${out:-$PWD/target/packages}
version=$(sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"/\1/p' Cargo.toml)
arch=$(uname -m)
# The same commit gives the same files.
SOURCE_DATE_EPOCH=${SOURCE_DATE_EPOCH:-$(git log -1 --format=%ct)}
export SOURCE_DATE_EPOCH

# Where it was built is nobody's business, and it would be in every message about an error.
CARGO_ENCODED_RUSTFLAGS=$(printf -- '--remap-path-prefix=%s\x1f--remap-path-prefix=%s' "$PWD=write" "${CARGO_HOME:-$HOME/.cargo}=cargo")
export CARGO_ENCODED_RUSTFLAGS
# In a folder of its own, as other flags would build everything again for the tests.
cargo build --locked --release -p write-app --target-dir target/package

name=write-app-$version-linux-$arch
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
tree=$work/$name
from=packaging/linux
install -Dm755 target/package/release/write-app "$tree/bin/write-app"
strip "$tree/bin/write-app"
if grep -qF -e "$PWD" -e "${CARGO_HOME:-$HOME/.cargo}" "$tree/bin/write-app"; then
    echo "The program says where it was built." >&2
    exit 1
fi
share=$tree/share
mkdir -p "$share/write-app" "$share/doc/write-app"
cp -r assets/fonts "$share/write-app/fonts"
install -Dm644 $from/write-app.desktop "$share/applications/write-app.desktop"
install -Dm644 $from/write-app.metainfo.xml "$share/metainfo/io.github.falaaaaaaafel.write.metainfo.xml"
sed -i "s/@VERSION@/$version/; s/@DATE@/$(date -u -d "@$SOURCE_DATE_EPOCH" +%F)/" "$share/metainfo/"*.xml
install -Dm644 $from/write-app.svg "$share/icons/hicolor/scalable/apps/write-app.svg"
for png in $from/icons/*.png; do
    size=$(basename "$png" .png)
    install -Dm644 "$png" "$share/icons/hicolor/${size}x$size/apps/write-app.png"
done
doc=$share/doc/write-app
install -Dm644 LICENSE "$doc/LICENSE"
python3 tools/licences.py "$doc/LICENCES-LIBRARIES.txt"
{
    for notice in assets/icons/LICENSE-phosphor assets/shapes/{NOTICE,LICENSE}-poi \
        assets/symbols/LICENSE-dingbat-to-unicode crates/write-cite/data/README.md \
        crates/write-quran/data/README.md crates/write-spell/words/{README.md,LICENCE-*}; do
        printf '=== %s ===\n\n' "${notice#assets/}"
        cat "$notice"
        printf '\n'
    done
} > "$doc/LICENCES-ASSETS.txt"
chmod -R u=rwX,go=rX "$tree"
find "$tree" -exec touch -hd "@$SOURCE_DATE_EPOCH" {} +
mkdir -p "$out"

# A file with everything, to put anywhere.
pack() { tar --sort=name --owner=0 --group=0 --numeric-owner --mtime="@$SOURCE_DATE_EPOCH" "$@"; }
install -m755 $from/install.sh "$tree/install.sh"
pack -C "$work" -cf - "$name" | gzip -9n > "$out/$name.tar.gz"
rm "$tree/install.sh"

# Arch, and what comes from it.
sum=$(sha256sum "$out/$name.tar.gz" | cut -d' ' -f1)
sed "s/@VERSION@/$version/; s/@SHA256@/$sum/" $from/PKGBUILD > "$out/PKGBUILD"

# Debian and Ubuntu.
made=("$name.tar.gz")
if command -v dpkg-deb > /dev/null; then
    case $arch in x86_64) deb=amd64 ;; aarch64) deb=arm64 ;; *) deb=$arch ;; esac
    root=$work/deb
    mkdir -p "$root/DEBIAN" "$root/usr"
    cp -a "$tree/bin" "$tree/share" "$root/usr/"
    # The place where Debian looks for it, and what it wants to know.
    {
        printf 'Write, https://github.com/falaaaaaaafel/write\nCopyright 2026 The Write authors\n\n'
        printf 'GPL-3.0-or-later, as below. What it is built from: LICENCES-LIBRARIES.txt and LICENCES-ASSETS.txt.\n\n'
        cat LICENSE
    } > "$root/usr/share/doc/write-app/copyright"
    rm "$root/usr/share/doc/write-app/LICENSE"
    # The oldest C library that has everything that the program cannot do without.
    libc=$(LC_ALL=C readelf -V "$tree/bin/write-app" | sed -n 's/.*Name: GLIBC_\([0-9.]*\) *Flags: none.*/\1/p' | sort -V | tail -1)
    sed "s/@VERSION@/$version/; s/@ARCH@/$deb/; s/@LIBC@/$libc/; s/@SIZE@/$(du -sk "$root/usr" | cut -f1)/" \
        $from/control > "$root/DEBIAN/control"
    find "$root" -exec touch -hd "@$SOURCE_DATE_EPOCH" {} +
    made+=("write-app_${version}_$deb.deb")
    dpkg-deb --root-owner-group -Zxz --build "$root" "$out/${made[1]}" > /dev/null
fi
cd "$out"
sha256sum "${made[@]}" > SHA256SUMS
ls -l "${made[@]}" PKGBUILD SHA256SUMS
