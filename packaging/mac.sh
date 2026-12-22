#!/bin/bash
# Builds dist/Velic.app: the player plus its own copy of ffmpeg / ffprobe and
# every library they load, so nothing else has to be installed. Then packs it
# as a disk image and as the archive the updater downloads.
#
#   [ARCH=x64|aarch64] packaging/mac.sh [--app-only]
set -euo pipefail
cd "$(dirname "$0")/.."

OUT="${OUT:-dist/Velic.app}"
# built and signed outside iCloud-synced folders (they add Finder data that signing refuses)
STAGE="$(mktemp -d)"
APP="$STAGE/Velic.app"
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
ARCH="${ARCH:-$(uname -m | sed 's/arm64/aarch64/;s/x86_64/x64/')}"
case "$ARCH" in
  aarch64) TARGET=aarch64-apple-darwin CONDA=osx-arm64 ;;
  x64) TARGET=x86_64-apple-darwin CONDA=osx-64 ;;
esac
FF="${FFMPEG_DIR:-target/ffmpeg-$CONDA}"
[ -x "$FF/bin/ffprobe" ] || packaging/ffmpeg.sh "$CONDA" "$PWD/$FF"
FFMPEG="$FF/bin/ffmpeg" FFPROBE="$FF/bin/ffprobe"

export MACOSX_DEPLOYMENT_TARGET=11.0
cargo build --release --locked --target "$TARGET"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Frameworks" "$APP/Contents/Resources"
cp "target/$TARGET/release/velic" "$APP/Contents/MacOS/"
cp "$(realpath "$FFMPEG")" "$APP/Contents/MacOS/ffmpeg"
cp "$(realpath "$FFPROBE")" "$APP/Contents/MacOS/ffprobe"
cp assets/app/velic.icns "$APP/Contents/Resources/Velic.icns"
cp LICENSE THIRD_PARTY.md "$APP/Contents/Resources/"
chmod u+w "$APP/Contents/MacOS/"*

# copy every non-system library ffmpeg / ffprobe need, and point them inside the app
python3 -I - "$APP" "$(realpath "$FFMPEG")" "$(realpath "$FFPROBE")" <<'PY'
import os, re, shutil, subprocess, sys
app = sys.argv[1]
macos, fw = f"{app}/Contents/MacOS", f"{app}/Contents/Frameworks"

def deps(f):
    out = subprocess.run(["otool", "-L", f], capture_output=True, text=True).stdout.splitlines()[1:]
    return [l.strip().split(" (")[0] for l in out]

def rpaths(f):
    out = subprocess.run(["otool", "-l", f], capture_output=True, text=True).stdout
    return re.findall(r"cmd LC_RPATH\n\s+cmdsize \d+\n\s+path (.+?) \(offset", out)

def resolve(ref, loader_real):
    d = os.path.dirname(loader_real)
    if ref.startswith("@loader_path/"):
        return os.path.realpath(os.path.join(d, ref[len("@loader_path/"):]))
    if ref.startswith("@rpath/"):
        for rp in rpaths(loader_real):
            rp = rp.replace("@loader_path", d)
            p = os.path.join(rp, ref[len("@rpath/"):])
            if os.path.exists(p):
                return os.path.realpath(p)
        return None
    if ref.startswith("/System/") or ref.startswith("/usr/lib/"):
        return None  # part of macOS
    return os.path.realpath(ref) if os.path.exists(ref) else None

copied = {}                      # real source path -> bundled name
todo = [(f"{macos}/ffmpeg", sys.argv[2]), (f"{macos}/ffprobe", sys.argv[3])]  # (bundled file, its original)
while todo:
    target, real = todo.pop()
    for ref in deps(target):
        src = resolve(ref, real)
        if not src:
            continue
        name = os.path.basename(src)
        new = f"@executable_path/../Frameworks/{name}"
        subprocess.run(["install_name_tool", "-change", ref, new, target], check=True, stderr=subprocess.DEVNULL)
        if src not in copied:
            copied[src] = name
            dst = f"{fw}/{name}"
            shutil.copy2(src, dst)
            os.chmod(dst, 0o755)
            subprocess.run(["install_name_tool", "-id", new, dst], check=True, stderr=subprocess.DEVNULL)
            todo.append((dst, src))
print(f"bundled {len(copied)} libraries")
PY

# libraries only run on the macOS they were built for, or newer
MIN_OS="$(for f in "$APP/Contents/MacOS/"* "$APP/Contents/Frameworks/"*; do otool -l "$f" | awk '/LC_BUILD_VERSION/{b=1} b&&/minos/{print $2; exit} /LC_VERSION_MIN_MACOSX/{v=1} v&&/version/{print $2; exit}'; done | sort -V | tail -1)"
echo "runs on macOS $MIN_OS or newer"

cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>Velic</string>
  <key>CFBundleDisplayName</key><string>Velic</string>
  <key>CFBundleIdentifier</key><string>io.github.harshrastogii.velic</string>
  <key>CFBundleExecutable</key><string>velic</string>
  <key>CFBundleIconFile</key><string>Velic</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$VERSION</string>
  <key>CFBundleVersion</key><string>$VERSION</string>
  <key>LSMinimumSystemVersion</key><string>$MIN_OS</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSHumanReadableCopyright</key><string>Made by Harsh Rastogi. Designed by JUXTOPPOSED.</string>
  <key>NSCameraUsageDescription</key><string>Velic plays and records from your camera when you open it as a capture device.</string>
  <key>NSMicrophoneUsageDescription</key><string>Velic plays and records sound from your microphone when you open it as a capture device.</string>
  <key>NSLocalNetworkUsageDescription</key><string>Velic finds TVs and speakers on your network to cast to, and streams to players on your network.</string>
  <key>CFBundleDocumentTypes</key><array>
    <dict>
      <key>CFBundleTypeName</key><string>Media</string>
      <key>CFBundleTypeRole</key><string>Viewer</string>
      <key>LSHandlerRank</key><string>Alternate</string>
      <key>LSItemContentTypes</key><array>
        <string>public.movie</string><string>public.audio</string><string>public.audiovisual-content</string><string>public.m3u-playlist</string>
      </array>
    </dict>
    <dict>
      <key>CFBundleTypeName</key><string>Other media</string>
      <key>CFBundleTypeRole</key><string>Viewer</string>
      <key>LSHandlerRank</key><string>Alternate</string>
      <key>CFBundleTypeExtensions</key><array>
        <string>mkv</string><string>webm</string><string>flv</string><string>avi</string><string>ts</string><string>m2ts</string><string>mts</string>
        <string>ogg</string><string>ogv</string><string>opus</string><string>flac</string><string>wma</string><string>wmv</string><string>xspf</string>
        <string>srt</string><string>ass</string><string>vtt</string>
      </array>
    </dict>
  </array>
</dict></plist>
PLIST

# ad-hoc signed (there is no paid Apple certificate): libraries first, then the programs, then the app
xattr -cr "$APP"
find "$APP/Contents/Frameworks" -name "*.dylib" -exec codesign --force -s - {} \; 2>/dev/null
codesign --force -s - "$APP/Contents/MacOS/ffmpeg" "$APP/Contents/MacOS/ffprobe"
codesign --force -s - "$APP"
codesign --verify --deep --strict "$APP"
mkdir -p "$(dirname "$OUT")"
rm -rf "$OUT"
ditto "$APP" "$OUT"
echo "Built $OUT ($(du -sh "$OUT" | cut -f1))"
if [ "${1:-}" != "--app-only" ]; then
  tar -czf "dist/Velic_mac_$ARCH.app.tar.gz" -C "$STAGE" Velic.app
  mkdir "$STAGE/dmg"
  mv "$APP" "$STAGE/dmg/"
  ln -s /Applications "$STAGE/dmg/Applications"
  # hdiutil sometimes finds the volume busy on build machines
  for try in 1 2 3 4; do
    hdiutil create -volname Velic -srcfolder "$STAGE/dmg" -ov -format UDZO "dist/Velic_mac_$ARCH.dmg" && break
    [ "$try" = 4 ] && exit 1
    sleep 5
  done
fi
rm -rf "$STAGE"
ls -lh dist | tail -n +2
