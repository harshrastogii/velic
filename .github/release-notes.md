A new playback engine, better subtitles, web video links, and the next episode plays on its own.

## Playback

- Velic now plays through libmpv, the player core that IINA and mpv use. Your graphics card does the decoding where it can, up to 4K, so large videos need much less work from the processor.
- Colours are more accurate. HDR films are converted to look right on a normal screen.
- When a video ends, the next episode in the same folder follows on.

## Subtitles

- Styled subtitles (ASS/SSA) keep their fonts, colours and positions.
- Subtitle files that match a video's name load by themselves.
- Chinese, Japanese and Korean text lines up properly.

## Controls

- Choose the keyboard shortcuts IINA uses in Settings, or keep Velic's own.
- Media keys and the system's Now Playing controls work with Velic.
- Open links from video sites, through yt-dlp.
- Make Velic your default player from Settings. It opens many more file types too.

## Good to know

- The download is larger, because the new engine comes with it.
- HDR films are shown in normal brightness, not yet in an HDR screen's extra brightness.
- Hardware decoding hasn't been tried on a Windows or Linux PC with a graphics card yet. If something looks wrong there, please [open an issue](https://github.com/harshrastogii/velic/issues).

Velic updates itself. To install it for the first time, see the [install steps](https://github.com/harshrastogii/velic#install).
