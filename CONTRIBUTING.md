# Working on Velic

## Build and run

You need [Rust](https://rustup.rs) and `ffmpeg` with `ffprobe` on your PATH, and libmpv: `brew install mpv` on a Mac, `libmpv2` on Ubuntu or Debian, `libmpv-2.dll` next to `velic.exe` on Windows. `VELIC_MPV` names another copy. Without libmpv Velic falls back to its plain ffmpeg playback, so if the picture looks wrong, `VELIC_DEBUG=1` prints whether libmpv is drawing it and keeps its log in the cache folder.

On Ubuntu or Debian, also:

```sh
sudo apt install pkg-config libasound2-dev libudev-dev libwayland-dev libxkbcommon-dev
```

```sh
cargo run --release
cargo test
```

Set `VELIC_STORE` to an empty folder to try things without touching your own library and settings. `velic FILE --screenshot out.png --start videos` draws one picture of a page and quits.

The online subtitle search needs a key for the [OpenSubtitles API](https://opensubtitles.stoplight.io), which is not in this repository: put one in a file called `opensubtitles.key`, or in `OPENSUBTITLES_KEY`, when building. Without it that search isn't shown. Releases take it from the `OPENSUBTITLES_KEY` secret. Their terms ask for one key per application, so never ask the people using Velic for one.

## Where things are

| | |
|---|---|
| `src/app.rs`, `src/app/` | the window: pages, player, panels, settings |
| `src/mpv.rs`, `src/app/player.rs` | playing: libmpv, loaded when Velic starts, draws into the window; settings become its properties |
| `src/audio.rs`, `src/video.rs`, `src/media.rs` | what libmpv can't do (cameras, going back in live streams, playing in reverse): ffmpeg runs as a separate program and sends raw sound and pictures |
| `src/app/keys.rs` | the shortcut sets |
| `src/design.rs`, `src/theme.rs` | colours, icons and controls |
| `src/platform.rs` | everything that differs between macOS, Windows and Linux |
| `src/update.rs` | the updater |
| `src/opensubtitles.rs`, `src/app/online.rs` | the online subtitle search and its dialog |
| `src/translations.tsv` | one row per text, one column per language; every row must be complete |
| `packaging/` | installers |

## Make a release

1. Change `version` in `Cargo.toml` and run `cargo check`, so `Cargo.lock` follows.
2. Write `.github/release-notes.md`. Its first line shows on the update card in the app.
3. Commit, then push a tag with the same version:

   ```sh
   git tag v0.3.0 && git push origin main v0.3.0
   ```

4. The Release workflow builds and tests every installer, signs `latest.json`, and makes a **draft** release. Nobody sees it yet.
5. Try an installer or two from the draft, then publish it. From that moment installed copies offer the update.

`latest.json` is signed with the `UPDATE_KEY` secret. Its public half is in `src/update.rs`, and installed copies accept nothing else. If the private key is lost, they can't be updated any more and have to be reinstalled by hand, so keep a copy somewhere safe and never commit it.

`packaging/mac.sh`, `packaging/linux.sh` and `packaging/windows.ps1` build the installers on their own system. `packaging/ffmpeg.sh` and `packaging/libmpv.sh` fetch or build what goes inside; on Linux the packages in `.github/linux-deps.sh` are needed for that. Signing on macOS is ad hoc: there is no paid certificate.
