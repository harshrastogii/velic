#!/bin/sh
# Installs the latest Velic on macOS or Linux.
#
#   curl -fsSL https://raw.githubusercontent.com/harshrastogii/velic/main/install.sh | sh
#
# macOS: puts Velic.app in /Applications (or ~/Applications).
# Linux: puts the AppImage in ~/.local/bin/velic and adds a menu entry.
# Velic keeps itself up to date after that.
set -eu

REPO="harshrastogii/velic"
BASE="${VELIC_BASE:-https://github.com/$REPO/releases/latest/download}"
RAW="https://raw.githubusercontent.com/$REPO/main"

say() { printf '\033[1m%s\033[0m\n' "$*"; }
fail() { printf '\033[31mError:\033[0m %s\n' "$*" >&2; exit 1; }

command -v curl >/dev/null 2>&1 || fail "curl is needed to download Velic."
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

case "$(uname -m)" in
  arm64 | aarch64) arch=aarch64 ;;
  x86_64 | amd64) arch=x64 ;;
  *) fail "Velic doesn't have a build for $(uname -m) yet." ;;
esac

# the download must match the checksum published with the release
fetch() {
  curl -fL --progress-bar "$BASE/$1" -o "$tmp/$1"
  curl -fsSL "$BASE/SHA256SUMS.txt" -o "$tmp/sums"
  want=$(awk -v f="$1" '$2 == f || $2 == "*" f {print $1}' "$tmp/sums")
  if command -v sha256sum >/dev/null 2>&1; then have=$(sha256sum "$tmp/$1"); else have=$(shasum -a 256 "$tmp/$1"); fi
  [ -n "$want" ] && [ "${have%% *}" = "$want" ] || fail "The download is damaged. Please try again."
}

case "$(uname -s)" in
  Darwin)
    say "Downloading Velic for macOS ($arch)…"
    fetch "Velic_mac_$arch.app.tar.gz"
    tar -xzf "$tmp/Velic_mac_$arch.app.tar.gz" -C "$tmp"
    need=$(plutil -extract LSMinimumSystemVersion raw "$tmp/Velic.app/Contents/Info.plist")
    os=$(sw_vers -productVersion)
    [ "$(printf '%s\n%s\n' "$need" "$os" | sort -V | head -1)" = "$need" ] || fail "Velic needs macOS $need or newer. This Mac has $os."
    dest="${VELIC_DEST:-/Applications}"
    [ -w "$dest" ] || { dest="$HOME/Applications"; mkdir -p "$dest"; }
    if [ -d "$dest/Velic.app" ]; then
      osascript -e 'quit app id "io.github.harshrastogii.velic"' >/dev/null 2>&1 || true
      rm -rf "$dest/Velic.app"
    fi
    ditto "$tmp/Velic.app" "$dest/Velic.app"
    say "Velic is installed in $dest."
    echo "Open it from Spotlight, or run: open -a Velic"
    ;;

  Linux)
    say "Downloading Velic for Linux ($arch)…"
    bin="$HOME/.local/bin"
    apps="$HOME/.local/share/applications"
    icons="$HOME/.local/share/icons/hicolor/scalable/apps"
    mkdir -p "$bin" "$apps" "$icons"
    fetch "Velic_linux_$arch.AppImage"
    chmod +x "$tmp/Velic_linux_$arch.AppImage"
    mv -f "$tmp/Velic_linux_$arch.AppImage" "$bin/velic"
    curl -fsSL "$RAW/assets/app/velic.svg" -o "$icons/velic.svg" || true
    curl -fsSL "$RAW/packaging/velic.desktop" | sed "s|^Exec=velic|Exec=\"$bin/velic\"|" > "$apps/io.github.harshrastogii.velic.desktop"
    command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$apps" >/dev/null 2>&1 || true
    say "Velic is installed at $bin/velic and in your app menu."
    case ":$PATH:" in *":$bin:"*) ;; *) echo "Add $bin to your PATH to run 'velic' from a terminal." ;; esac
    ;;

  *) fail "This script is for macOS and Linux. On Windows, see https://github.com/$REPO#install" ;;
esac
