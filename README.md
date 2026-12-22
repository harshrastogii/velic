<p align="center"><img src="assets/app/velic.svg" width="96" alt=""></p>
<h1 align="center">Velic</h1>
<p align="center">A video and music player for macOS, Windows and Linux.<br>Made by Harsh Rastogi. Designed by JUXTOPPOSED.</p>

![The player](docs/player.png)

Velic plays almost any video or music file, network stream or disc. It is written in Rust with [egui](https://github.com/emilk/egui), and does its decoding with the copy of ffmpeg it brings along.

## Install

**macOS** (11 or newer, Apple silicon or Intel)

```sh
brew install --cask harshrastogii/tap/velic
```

or `curl -fsSL https://raw.githubusercontent.com/harshrastogii/velic/main/install.sh | sh`

**Windows** (10 or 11, 64-bit), in PowerShell

```powershell
irm https://raw.githubusercontent.com/harshrastogii/velic/main/install.ps1 | iex
```

**Linux** (glibc 2.35 or newer, for example Ubuntu 22.04 or Fedora 36)

```sh
curl -fsSL https://raw.githubusercontent.com/harshrastogii/velic/main/install.sh | sh
```

Or download a file:

| | |
|---|---|
| macOS, Apple silicon | [Velic_mac_aarch64.dmg](https://github.com/harshrastogii/velic/releases/latest/download/Velic_mac_aarch64.dmg) |
| macOS, Intel | [Velic_mac_x64.dmg](https://github.com/harshrastogii/velic/releases/latest/download/Velic_mac_x64.dmg) |
| Windows | [Velic_windows_x64-setup.exe](https://github.com/harshrastogii/velic/releases/latest/download/Velic_windows_x64-setup.exe) |
| Linux, x86-64 | [AppImage](https://github.com/harshrastogii/velic/releases/latest/download/Velic_linux_x64.AppImage) · [.deb](https://github.com/harshrastogii/velic/releases/latest/download/Velic_linux_x64.deb) · [.rpm](https://github.com/harshrastogii/velic/releases/latest/download/Velic_linux_x64.rpm) |
| Linux, ARM64 | [AppImage](https://github.com/harshrastogii/velic/releases/latest/download/Velic_linux_aarch64.AppImage) · [.deb](https://github.com/harshrastogii/velic/releases/latest/download/Velic_linux_aarch64.deb) · [.rpm](https://github.com/harshrastogii/velic/releases/latest/download/Velic_linux_aarch64.rpm) |

### The first time you open it

Velic isn't signed with a paid Apple or Microsoft certificate, so your system may warn you once.

- **macOS:** open Velic, close the warning, then go to System Settings › Privacy & Security and click **Open Anyway**.
- **Windows:** click **More info**, then **Run anyway**.

### Updates

Velic looks for a new version when it starts and offers to install it. Every update is checked against a signing key built into the app before it is installed. You can turn the check off in Settings. This is the only request Velic makes on its own at launch.

## What it does

![The library](docs/library.png)

- **Library:** videos and music from your folders, with covers, artists, albums, genres, favourites, playlists and Continue Watching.
- **Player:** subtitles in all common formats, audio and subtitle sync, bookmarks, A–B loop, speed from 0.25× to 2×, playing in reverse, frame by frame, snapshots and recording.
- **Sound and picture:** equalizer, compressor, spatial sound and visualizers; colour, crop, rotate, sharpen, deinterlace and many effects.
- **Sources:** files, network streams (HLS, DASH, RTSP and more), discs, cameras, microphones and your screen.
- **Sending:** convert files, stream to your network, cast to DLNA TVs, or control Velic from a phone's browser.
- **Yours to arrange:** drag the buttons of the player bar where you want them, change every shortcut, pick a light or dark theme and an accent colour, and save it all as profiles.
- **Nine languages:** English, German, Spanish, French, Italian, Japanese, Portuguese, Russian and Chinese.

![The light theme](docs/light.png)

## Coming soon

- **Media keys:** Play and skip with Velic's own shortcuts, which you can change.
- **DVD and Blu-ray menus:** Discs play title by title; copy-protected discs don't open yet.
- **Chromecast and AirPlay:** Casting reaches DLNA TVs and speakers for now.
- **Tray icon on Windows and Linux:** The menu-bar icon is on the Mac only.
- **Notifications on Windows and Linux:** “Now playing” notifications are on the Mac only.
- **Video wallpaper on Windows and Linux:** Playing a video as the desktop is on the Mac only.
- **Pausing for other apps on Windows and Linux:** Velic can pause when another app plays sound on the Mac only.
- **Full skins:** Skins change the accent colour; whole VLC skin files don't load yet.
- **Last.fm without a helper app:** Songs you play are sent through an address you enter in Settings.
- **Camera recordings with sound on Linux:** The camera's picture is recorded without the microphone.
- **Screen readers:** The window doesn't describe itself to them yet.

## Build it yourself

You need [Rust](https://rustup.rs) and `ffmpeg` on your PATH. Then `cargo run --release`. [CONTRIBUTING.md](CONTRIBUTING.md) has the Linux packages, the installers and how a release is made.

## Licence

The code is under the [GNU GPL 3.0](LICENSE) or later. The design is based on ["VLC Redesign" by JUXTOPPOSED](https://www.figma.com/community/file/1691465999134370980/vlc-redesign), under CC BY 4.0, with changes. [THIRD_PARTY.md](THIRD_PARTY.md) lists the rest. Velic is not affiliated with VideoLAN or VLC.
