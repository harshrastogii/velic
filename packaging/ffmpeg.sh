#!/bin/bash
# Fetches ffmpeg and ffprobe with their libraries.
#
# Windows and Linux: BtbN's builds (the ones ffmpeg.org links to), checked
# against the published checksums. macOS: conda-forge's, which run on macOS 11
# and newer, on Apple silicon and Intel; OUTDIR is then a folder with bin/ and
# lib/ that packaging/mac.sh picks from. All of them add libmpv, the player
# core, which uses the same libraries (packaging/libmpv.sh).
#
#   packaging/ffmpeg.sh win64|linux64|linuxarm64|osx-64|osx-arm64 OUTDIR
set -euo pipefail
case "$1" in osx-*)
  TOOL="$(command -v micromamba || true)"
  TMP="$(mktemp -d)"
  trap 'rm -rf "$TMP"' EXIT
  HOST="$(uname -m | sed 's/x86_64/osx-64/;s/arm64/osx-arm64/')"
  if [ -z "$TOOL" ]; then
    curl -sSfL --retry 5 --retry-all-errors "https://micro.mamba.pm/api/micromamba/$HOST/latest" | tar -xj -C "$TMP" bin/micromamba
    TOOL="$TMP/bin/micromamba"
  fi
  MAMBA_ROOT_PREFIX="$TMP/root" "$TOOL" create -y -q --no-rc --platform "$1" -c conda-forge -p "$2" "ffmpeg=${FFMPEG_VERSION:-9.1}=gpl*" \
    libass libplacebo lcms2 libjpeg-turbo libiconv expat
  # tools for this very Mac: emulated ones can't start Apple's compilers
  MAMBA_ROOT_PREFIX="$TMP/root" "$TOOL" create -y -q --no-rc --platform "$HOST" -c conda-forge -p "$TMP/tools" meson ninja pkg-config
  PATH="$TMP/tools/bin:$PATH" "$(dirname "$0")/libmpv.sh" "$1" "$2"
  "$2/bin/ffmpeg" -version | sed -n 1p
  exit
esac
PLATFORM="$1" OUT="$2" BRANCH="${FFMPEG_BRANCH:-8.1}"
BASE="https://github.com/BtbN/FFmpeg-Builds/releases/download/latest"
EXT=tar.xz; [ "$PLATFORM" = win64 ] && EXT=zip
FILE="ffmpeg-n$BRANCH-latest-$PLATFORM-gpl-shared-$BRANCH.$EXT"
TMP="$(mktemp -d)"
get() { curl -sSfL --retry 5 --retry-all-errors --retry-delay 10 -o "$TMP/$1" "$BASE/$1"; }
get "$FILE"
get checksums.sha256
(cd "$TMP" && grep -E "[ *]$FILE\$" checksums.sha256 | sha256sum -c -)
mkdir -p "$OUT" "$TMP/x"
if [ "$EXT" = zip ]; then
  # Windows' own tar opens zip files; Git's bash has no unzip
  TAR="$(cygpath -u "${SYSTEMROOT:-C:/Windows}")/System32/tar.exe"
  "$TAR" -xf "$(cygpath -w "$TMP/$FILE")" -C "$(cygpath -w "$TMP/x")"
  cp "$TMP"/x/*/bin/{ffmpeg.exe,ffprobe.exe,*.dll} "$OUT/"
  "$(dirname "$0")/libmpv.sh" "$PLATFORM" "$OUT"
else
  tar -xJf "$TMP/$FILE" -C "$TMP/x"
  cp "$TMP"/x/*/bin/{ffmpeg,ffprobe} "$OUT/"
  # only the names the programs load (libavcodec.so.62), as real files
  for lib in "$TMP"/x/*/lib/*.so.*; do
    name="$(objdump -p "$lib" | awk '/SONAME/{print $2}')"
    cp -L "$lib" "$OUT/$name"
  done
  "$(dirname "$0")/libmpv.sh" "$PLATFORM" "$OUT" "$TMP"/x/*
  for f in "$OUT"/{ffmpeg,ffprobe,*.so.*}; do patchelf --set-rpath '$ORIGIN' "$f"; done
fi
rm -rf "$TMP"
ls -lh "$OUT"
