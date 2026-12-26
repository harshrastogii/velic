#!/bin/bash
# Builds dist/Velic.app: the player plus its own ffmpeg, ffprobe, libmpv and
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
[ -f "$FF/lib/libmpv.2.dylib" ] || packaging/ffmpeg.sh "$CONDA" "$PWD/$FF"
FFMPEG="$FF/bin/ffmpeg" FFPROBE="$FF/bin/ffprobe"

export MACOSX_DEPLOYMENT_TARGET=11.0
[ ! -f opensubtitles.key ] || export OPENSUBTITLES_KEY="$(tr -d '[:space:]' < opensubtitles.key)"
cargo build --release --locked --target "$TARGET"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Frameworks" "$APP/Contents/Resources"
cp "target/$TARGET/release/velic" "$APP/Contents/MacOS/"
cp "$(realpath "$FFMPEG")" "$APP/Contents/MacOS/ffmpeg"
cp "$(realpath "$FFPROBE")" "$APP/Contents/MacOS/ffprobe"
cp assets/app/velic.icns "$APP/Contents/Resources/Velic.icns"
cp LICENSE THIRD_PARTY.md "$APP/Contents/Resources/"
chmod u+w "$APP/Contents/MacOS/"*

cp "$(realpath "$FF/lib/libmpv.2.dylib")" "$APP/Contents/Frameworks/libmpv.2.dylib"
chmod u+w "$APP/Contents/Frameworks/"*

# copy every non-system library they need, and point them inside the app
python3 -I - "$APP" "$(realpath "$FFMPEG")" "$(realpath "$FFPROBE")" "$(realpath "$FF/lib/libmpv.2.dylib")" <<'PY'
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
mpv = f"{fw}/libmpv.2.dylib"
subprocess.run(["install_name_tool", "-id", "@executable_path/../Frameworks/libmpv.2.dylib", mpv], check=True, stderr=subprocess.DEVNULL)
for rp in rpaths(mpv):
    subprocess.run(["install_name_tool", "-delete_rpath", rp, mpv], check=True, stderr=subprocess.DEVNULL)
todo = [(f"{macos}/ffmpeg", sys.argv[2]), (f"{macos}/ffprobe", sys.argv[3]), (mpv, sys.argv[4])]  # (bundled file, its original)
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
MIN_OS="$(for f in "$APP/Contents/MacOS/"* "$APP/Contents/Frameworks/"*; do otool -l "$f" | awk '/LC_BUILD_VERSION/{b=1} b&&!n&&/minos/{print $2; n=1} /LC_VERSION_MIN_MACOSX/{v=1} v&&!n&&/version/{print $2; n=1}'; done | sort -V | tail -1)"
echo "runs on macOS $MIN_OS or newer"

strings() { for x in "$@"; do printf '<string>%s</string>' "$x"; done; }
# formats macOS has no name of its own for
types() { # what they are, extensions...
  local is="$1"; shift
  for x in "$@"; do
    printf '    <dict><key>UTTypeIdentifier</key><string>io.github.harshrastogii.velic.%s</string><key>UTTypeDescription</key><string>%s file</string>' "$x" "$(echo "$x" | tr a-z A-Z)"
    printf '<key>UTTypeConformsTo</key><array><string>%s</string></array>' "$is"
    printf '<key>UTTypeTagSpecification</key><dict><key>public.filename-extension</key><array><string>%s</string></array></dict></dict>\n' "$x"
  done
}
VIDEO=(mkv mk3d vob divx xvid amv trp h264 h265 hevc vc1 y4m)
AUDIO=(mka ape dff dsf dts mpc spx tak thd tta voc vox wv aa3)
TEXT=(xspf srt ass ssa)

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
        <string>public.movie</string><string>public.audio</string><string>public.audiovisual-content</string>
        <string>public.m3u-playlist</string><string>public.pls-playlist</string><string>org.w3.webvtt</string>
        $(for x in "${VIDEO[@]}" "${AUDIO[@]}" "${TEXT[@]}"; do strings "io.github.harshrastogii.velic.$x"; done)
      </array>
    </dict>
    <dict>
      <key>CFBundleTypeName</key><string>Other media</string>
      <key>CFBundleTypeRole</key><string>Viewer</string>
      <key>LSHandlerRank</key><string>Alternate</string>
      <key>CFBundleTypeExtensions</key><array>
        $(strings "${VIDEO[@]}" "${AUDIO[@]}" "${TEXT[@]}" webm flv f4v avi wmv asf ts m2ts mts m2v mxf ogm rm rmvb ogg oga ogv opus flac wma ra w64 vtt pls)
      </array>
    </dict>
    <dict>
      <key>CFBundleTypeName</key><string>Folder</string>
      <key>CFBundleTypeRole</key><string>Viewer</string>
      <key>LSHandlerRank</key><string>None</string>
      <key>LSItemContentTypes</key><array><string>public.folder</string></array>
    </dict>
  </array>
  <key>CFBundleURLTypes</key><array>
    <dict>
      <key>CFBundleURLName</key><string>Velic link</string>
      <key>CFBundleURLSchemes</key><array><string>velic</string></array>
    </dict>
  </array>
  <key>UTImportedTypeDeclarations</key><array>
$(types public.movie "${VIDEO[@]}")
$(types public.audio "${AUDIO[@]}")
$(types public.text "${TEXT[@]}")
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
