#!/bin/bash
# Adds libmpv, the player core, next to the ffmpeg that packaging/ffmpeg.sh
# fetched. That script calls this one.
#
#   packaging/libmpv.sh osx-64|osx-arm64 PREFIX          PREFIX/lib/libmpv.2.dylib (needs meson, ninja, pkg-config)
#   packaging/libmpv.sh linux64|linuxarm64 OUTDIR FFMPEG  OUTDIR/libmpv.so.2
#   packaging/libmpv.sh win64 OUTDIR                      OUTDIR/libmpv-2.dll, OUTDIR/spare/vulkan-1.dll
#
# macOS and Linux: built here from mpv's source, against the very libraries
# ffmpeg came with. (conda-forge has a libmpv for the Mac, but without
# VideoToolbox for OpenGL: every decoded picture would be copied out of the
# graphics card and back.) Windows: the build mpv.io links to, checked against
# the checksum GitHub lists; it has its own copy of ffmpeg inside.
set -euo pipefail
PLATFORM="$1"
OUT="$(cd "$2" && pwd)"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
fetch() { curl -sSfL --retry 5 --retry-all-errors --retry-delay 10 "$@"; }
# name, address, tag, the commit that tag must be
source_of() {
  git clone -q --depth 1 -b "$3" --recurse-submodules --shallow-submodules -c advice.detachedHead=false "$2" "$TMP/$1"
  [ "$(git -C "$TMP/$1" rev-parse HEAD)" = "$4" ] || { echo "$1 $3 isn't the source expected" >&2; exit 1; }
}
mpv_source() { source_of mpv "${MPV_SOURCE:-https://github.com/mpv-player/mpv.git}" v0.42.0 b0841e8c4d156b8403dc1876c4cbd9011eb583f3; }
MPV_OPTIONS=(--libdir=lib --buildtype=release --wrap-mode=nodownload -Dauto_features=disabled
  -Dlibmpv=true -Dcplayer=false -Dbuild-date=false -Dgl=enabled -Dplain-gl=enabled -Diconv=enabled -Dlibavdevice=enabled -Dzlib=enabled)

case "$PLATFORM" in
osx-*)
  CPU=arm64; [ "$PLATFORM" = osx-64 ] && CPU=x86_64
  export MACOSX_DEPLOYMENT_TARGET=11.0
  export PKG_CONFIG_LIBDIR="$OUT/lib/pkgconfig:$OUT/share/pkgconfig"
  export CC="clang -arch $CPU" OBJC="clang -arch $CPU" CXX="clang++ -arch $CPU"
  export LDFLAGS="-L$OUT/lib -Wl,-rpath,$OUT/lib -Wl,-headerpad_max_install_names -framework Foundation -framework CoreVideo -framework IOSurface -lobjc $OUT/lib/libiconv.dylib"
  mpv_source
  # the decoder's OpenGL side needs the OpenGL framework, not mpv's own Mac window
  sed -i '' "s/features\['cocoa'\] and GL.found()/GL.found()/" "$TMP/mpv/meson.build"
  # and CoreAudio's side a helper file that otherwise comes with that window
  sed -i '' "s|'audio/out/ao_coreaudio_utils.c')|'audio/out/ao_coreaudio_utils.c', 'osdep/utils-mac.c')|" "$TMP/mpv/meson.build"
  meson setup "$TMP/build" "$TMP/mpv" --prefix="$OUT" "${MPV_OPTIONS[@]}" \
    -Dcocoa=disabled -Dgl-cocoa=enabled -Dvideotoolbox-gl=enabled -Dcoreaudio=enabled -Davfoundation=enabled \
    -Djpeg=enabled -Dlcms2=enabled -Dvector=enabled
  meson compile -C "$TMP/build"
  meson install -C "$TMP/build" --quiet
  # meson lets missing functions through; they would crash only once they are called
  # (_objc_msgSend is there: older linkers only leave it to libobjc, linked above)
  if nm -m "$OUT/lib/libmpv.2.dylib" | grep "dynamically looked up" | grep -v " _objc_msgSend "; then
    echo "libmpv lacks the functions above" >&2; exit 1
  fi
  ;;

linux*)
  FFMPEG="$(cd "$3" && pwd)" P="$TMP/prefix"
  # Ubuntu's meson is too old for these
  python3 -m venv "$TMP/venv"
  "$TMP/venv/bin/pip" -q install meson==1.9.1 ninja==1.13.0
  export PATH="$TMP/venv/bin:$PATH"
  # ffmpeg's .pc files name the folder it was built in
  sed -i "s|^prefix=.*|prefix=$FFMPEG|" "$FFMPEG"/lib/pkgconfig/*.pc
  export PKG_CONFIG_PATH="$FFMPEG/lib/pkgconfig:$P/lib/pkgconfig"
  export LIBRARY_PATH="$FFMPEG/lib"
  source_of ass https://github.com/libass/libass.git 0.17.5 4a05d8127f525943ebf45fdc6497c9e665947f0d
  source_of placebo https://github.com/haasn/libplacebo.git v7.387.0 275f7dea27924cdd34ab2e6c20e448b6bc4fab65
  source_of nv https://github.com/FFmpeg/nv-codec-headers.git n12.1.14.0 1889e62e2d35ff7aa9baca2bceb14f053785e6f1
  make -s -C "$TMP/nv" install PREFIX="$P"
  STATIC=(--prefix="$P" --libdir=lib --buildtype=release --default-library=static --wrap-mode=nodownload -Dauto_features=disabled -Db_staticpic=true)
  meson setup "$TMP/ass/build" "$TMP/ass" "${STATIC[@]}" -Dfontconfig=enabled -Dasm=disabled
  meson install -C "$TMP/ass/build" --quiet
  meson setup "$TMP/placebo/build" "$TMP/placebo" "${STATIC[@]}" -Dopengl=enabled -Dgl-proc-addr=enabled -Ddemos=false
  meson install -C "$TMP/placebo/build" --quiet
  # its C++ part, built in: mpv is linked as plain C
  sed -i 's/^Libs:.*/& -l:libstdc++.a/' "$P/lib/pkgconfig/libplacebo.pc"
  mpv_source
  # Hardware decoding through VA-API needs the graphics card, not mpv's own
  # full-screen output on it, which would ask for more than Ubuntu 22.04 has
  sed -i "s/dependency('libdrm', version: '>= [0-9.]*', required: get_option('drm'))/dependency('libdrm')/; s/libva.found() and features\['drm'\]/libva.found()/" "$TMP/mpv/meson.build"
  LDFLAGS="-Wl,-rpath-link,$FFMPEG/lib -Wl,--exclude-libs,ALL -Wl,-z,defs" meson setup "$TMP/build" "$TMP/mpv" --prefix="$P" "${MPV_OPTIONS[@]}" \
    -Dalsa=enabled -Dpulse=enabled -Degl=enabled -Dvaapi=enabled -Dvaapi-drm=enabled \
    -Dcuda-hwaccel=enabled -Dcuda-interop=enabled
  meson compile -C "$TMP/build"
  install -m755 "$TMP/build/libmpv.so.2" "$OUT/libmpv.so.2"
  strip --strip-unneeded "$OUT/libmpv.so.2"
  ;;

win64)
  native() { cygpath -w "$1" 2>/dev/null || echo "$1"; }
  API=https://api.github.com/repos/shinchiro/mpv-winbuild-cmake/releases/latest
  AUTH=(); [ -z "${GH_TOKEN:-}" ] || AUTH=(-H "Authorization: Bearer $GH_TOKEN")
  fetch ${AUTH[@]+"${AUTH[@]}"} -o "$TMP/release.json" "$API"
  # its plain 64-bit build (x86_64-v3 needs a newer processor)
  read -r URL SHA < <(python - "$(native "$TMP/release.json")" <<'PY'
import json, re, sys
sys.stdout.reconfigure(newline="\n")  # a CR LF line end would stick to the checksum
for a in json.load(open(sys.argv[1], encoding="utf-8"))["assets"]:
    if re.fullmatch(r"mpv-dev-x86_64-\d+-git-\w+\.7z", a["name"]):
        print(a["browser_download_url"], a["digest"].removeprefix("sha256:"))
PY
)
  [ -n "$URL" ] && [ "${#SHA}" = 64 ] || { echo "no libmpv for Windows in $API" >&2; exit 1; }
  fetch -o "$TMP/mpv.7z" "$URL"
  echo "$SHA  $TMP/mpv.7z" | sha256sum -c -
  7z e -y -bso0 "-o$(native "$OUT")" "$(native "$TMP/mpv.7z")" libmpv-2.dll
  # Vulkan's loader, for the PCs whose graphics driver brings none (load_spares in src/mpv.rs)
  VK=1.4.370.0
  fetch -o "$TMP/vk.zip" "https://sdk.lunarg.com/sdk/download/$VK/windows/VulkanRT-X64-$VK-Components.zip"
  echo "c6da9e9a9cd77302e93fa4d1c5e1bbe7587abad80108d5dbebebe0d9ee9dd82f  $TMP/vk.zip" | sha256sum -c -
  7z x -y -bso0 "-o$(native "$TMP/vk")" "$(native "$TMP/vk.zip")"
  mkdir -p "$OUT/spare"
  cp "$TMP"/vk/*/x64/vulkan-1.dll "$TMP"/vk/*/VulkanRT-License.txt "$OUT/spare/"
  ;;
esac
ls -lh "$OUT"/libmpv* "$OUT"/lib/libmpv* 2>/dev/null || true
