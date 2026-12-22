#!/bin/bash
# Builds the AppImage, .deb and .rpm into dist/. Needs patchelf, dpkg-deb,
# rpmbuild, curl and the libraries listed in CONTRIBUTING.md.
set -euo pipefail
cd "$(dirname "$0")/.."
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
case "$(uname -m)" in
  x86_64) ARCH=x64 DEB=amd64 FF=linux64 ;;
  aarch64) ARCH=aarch64 DEB=arm64 FF=linuxarm64 ;;
esac
cargo build --release --locked
mkdir -p dist
W="$(mktemp -d)"

# ---- the files every package shares
R="$W/root"
LIB="$R/usr/lib/velic"
mkdir -p "$LIB" "$R/usr/bin" "$R/usr/share/"{applications,metainfo,doc/velic}
packaging/ffmpeg.sh "$FF" "$LIB"
install -m755 target/release/velic "$LIB/velic"
ln -s ../lib/velic/velic "$R/usr/bin/velic"
cp packaging/velic.desktop "$R/usr/share/applications/io.github.harshrastogii.velic.desktop"
cp packaging/velic.metainfo.xml "$R/usr/share/metainfo/io.github.harshrastogii.velic.metainfo.xml"
cp LICENSE THIRD_PARTY.md "$R/usr/share/doc/velic/"
install -Dm644 assets/app/velic.png "$R/usr/share/icons/hicolor/512x512/apps/velic.png"
install -Dm644 assets/app/velic.svg "$R/usr/share/icons/hicolor/scalable/apps/velic.svg"

# ---- .deb
echo deb > "$LIB/package-kind"
D="$W/deb"; cp -a "$R" "$D"; mkdir "$D/DEBIAN"
cat > "$D/DEBIAN/control" <<CTL
Package: velic
Version: $VERSION
Architecture: $DEB
Maintainer: Harsh Rastogi <190605854+harshrastogii@users.noreply.github.com>
Section: video
Priority: optional
Depends: libasound2 | libasound2t64, libgl1, libxkbcommon0, libxkbcommon-x11-0, libx11-6, libxcursor1, libxi6, libxrandr2, curl, xdg-utils
Recommends: libva-drm2, xdg-desktop-portal, pkexec | policykit-1
Homepage: https://github.com/harshrastogii/velic
Installed-Size: $(du -sk "$D/usr" | cut -f1)
Description: Video and music player
 Plays almost any video or music file, network stream or disc, with
 subtitles, an equalizer, a music library, recording, streaming and casting.
CTL
dpkg-deb --root-owner-group -Zxz --build "$D" "dist/Velic_linux_$ARCH.deb"

# ---- .rpm
echo rpm > "$LIB/package-kind"
cat > "$W/velic.spec" <<SPEC
Name: velic
Version: $VERSION
Release: 1
Summary: Video and music player
License: GPL-3.0-or-later
URL: https://github.com/harshrastogii/velic
AutoReqProv: no
Requires: curl
Requires: xdg-utils
Requires: libasound.so.2()(64bit)
Requires: libGL.so.1()(64bit)
Requires: libEGL.so.1()(64bit)
Requires: libxkbcommon.so.0()(64bit)
Requires: libxkbcommon-x11.so.0()(64bit)
Requires: libX11.so.6()(64bit)
Requires: libXcursor.so.1()(64bit)
Requires: libXi.so.6()(64bit)
Requires: libXrandr.so.2()(64bit)
Recommends: libva
%define _build_id_links none
%define __os_install_post %{nil}
%description
Plays almost any video or music file, network stream or disc, with
subtitles, an equalizer, a music library, recording, streaming and casting.
%install
cp -a $R/. %{buildroot}/
%files
/usr/bin/velic
/usr/lib/velic
/usr/share/applications/io.github.harshrastogii.velic.desktop
/usr/share/metainfo/io.github.harshrastogii.velic.metainfo.xml
/usr/share/doc/velic
/usr/share/icons/hicolor/512x512/apps/velic.png
/usr/share/icons/hicolor/scalable/apps/velic.svg
SPEC
rpmbuild -bb --quiet --define "_topdir $W/rpm" "$W/velic.spec"
cp "$W"/rpm/RPMS/*/*.rpm "dist/Velic_linux_$ARCH.rpm"

# ---- AppImage
rm "$LIB/package-kind"
A="$W/AppDir"; cp -a "$R" "$A"
# not every desktop comes with curl, which updates and cover art use
cp /usr/bin/curl "$A/usr/lib/velic/curl"
ldd /usr/bin/curl | awk '$3 ~ /^\// {print $3}' | grep -vE '/(ld-linux|libc|libm|libdl|librt|libpthread|libresolv)[-.]' | while read -r l; do
  cp -L "$l" "$A/usr/lib/velic/"
  patchelf --force-rpath --set-rpath '$ORIGIN' "$A/usr/lib/velic/$(basename "$l")"
done
patchelf --force-rpath --set-rpath '$ORIGIN' "$A/usr/lib/velic/curl"
ln -s usr/lib/velic/velic "$A/AppRun"
cp packaging/velic.desktop "$A/io.github.harshrastogii.velic.desktop"
cp assets/app/velic.png "$A/velic.png"
ln -s velic.png "$A/.DirIcon"
TOOL="$W/appimagetool"
curl -sSfL --retry 5 --retry-all-errors -o "$TOOL" "https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-$(uname -m).AppImage"
chmod +x "$TOOL"
ARCH="$(uname -m)" "$TOOL" --appimage-extract-and-run --no-appstream "$A" "dist/Velic_linux_$ARCH.AppImage"
rm -rf "$W"
ls -lh dist
