#!/bin/bash
# Starts a built Velic with a made-up video and song, has it draw its player
# and library into pictures, and fails when a picture is missing or blank.
#
#   packaging/smoke.sh PATH/TO/velic OUTDIR
set -euo pipefail
VELIC="$1" OUT="$2"
mkdir -p "$OUT/media"
OUT="$(cd "$OUT" && pwd)"
LIMIT="$(command -v timeout >/dev/null && echo timeout -k 5 120 || true)"
native() { if command -v cygpath >/dev/null; then cygpath -m "$1"; else echo "$1"; fi; }
# the copies of ffmpeg and ffprobe that come with the app
DIR="$(dirname "$VELIC")"
[ -x "$DIR/ffmpeg" ] || [ -x "$DIR/ffmpeg.exe" ] || DIR="$(dirname "$(readlink -f "$VELIC")")"
"$VELIC" --version
"$DIR/ffmpeg" -v error -y -f lavfi -i testsrc2=s=640x360:r=30:d=20 -f lavfi -i sine=d=20 -pix_fmt yuv420p -c:v libx264 -c:a aac "$(native "$OUT/media/Test card.mp4")"
"$DIR/ffmpeg" -v error -y -f lavfi -i sine=440:d=20 -metadata title=Tone -metadata artist=Velic "$(native "$OUT/media/Tone.mp3")"
# past the welcome screens
mkdir -p "$OUT/store"; echo 1 > "$OUT/store/onboarded"
export VELIC_STORE="$(native "$OUT/store")"
shot() { # name, arguments...
  local name="$1"; shift
  local pic; pic="$(native "$OUT/$name.png")"
  rm -f "$pic"
  $LIMIT "$VELIC" "$@" --screenshot "$pic" || { echo "$name: exit code $?"; exit 1; }
  [ -s "$pic" ] || { echo "$name: no picture"; exit 1; }
  # a drawn window has many brightness levels; a blank one has none
  local range
  range="$("$DIR/ffmpeg" -v error -i "$pic" -vf signalstats,metadata=print:key=lavfi.signalstats.YMAX:file=- -f null - | sed -n 's/.*YMAX=//p' | tr -d '\r')"
  echo "$name: drawn, brightest $range"
  [ "${range%.*}" -gt 100 ] || { echo "$name is blank"; exit 1; }
}
shot player "$(native "$OUT/media/Test card.mp4")"
shot library "$(native "$OUT/media/Test card.mp4")" "$(native "$OUT/media/Tone.mp3")" --start videos
