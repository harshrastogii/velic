# Third-party work in Velic

**Design.** The interface is based on
["VLC Redesign" by JUXTOPPOSED](https://www.figma.com/community/file/1691465999134370980/vlc-redesign),
including its icon set, under
[CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Changes were made: a
new name and logo, and screens the design doesn't have. JUXTOPPOSED has not
endorsed Velic. Velic was made by Harsh Rastogi and designed by
JUXTOPPOSED.

**libmpv** plays the files: it is the core of the
[mpv](https://github.com/mpv-player/mpv) player, by the mpv developers, as a
library next to Velic, under the GNU General Public License, version 2 or
later. For macOS and Linux it is built from mpv 0.42.0 by
`packaging/libmpv.sh`, which holds the exact recipe and the few lines it
changes. The Windows copy comes from
[mpv-winbuild-cmake](https://github.com/shinchiro/mpv-winbuild-cmake), whose
page has the build recipe and the sources. Inside or next to it are
[libass](https://github.com/libass/libass) (ISC licence), which draws the
subtitles, [libplacebo](https://code.videolan.org/videolan/libplacebo)
(LGPL 2.1 or later), [Little CMS](https://www.littlecms.com) (MIT) and, on
Linux, the headers of
[nv-codec-headers](https://github.com/FFmpeg/nv-codec-headers) (MIT). On Windows
the `spare` folder holds the
[Vulkan loader](https://github.com/KhronosGroup/Vulkan-Loader) (Apache 2.0), as
published by LunarG, for PCs whose graphics driver doesn't bring one.

**ffmpeg and ffprobe** do the encoding, recording and streaming, and their
libraries decode for libmpv. They are separate programs shipped next to Velic, under the GNU General Public License
(they include x264 and x265). Source: <https://ffmpeg.org/download.html>.
The Windows and Linux copies come from
[BtbN's builds](https://github.com/BtbN/FFmpeg-Builds), the Mac copies from
[conda-forge](https://github.com/conda-forge/ffmpeg-feedstock); both pages have the exact
build recipes and sources.

**Inter** by Rasmus Andersson and contributors, under the
[SIL Open Font License 1.1](https://openfontlicense.org).

**Rust libraries**, among them [egui](https://github.com/emilk/egui),
[winit](https://github.com/rust-windowing/winit) and
[rodio](https://github.com/RustAudio/rodio) and
[souvlaki](https://github.com/Sinono3/souvlaki) (media keys), under the MIT, Apache 2.0 and
similar licences. `Cargo.lock` lists every one with its version.

**yt-dlp** isn't part of Velic. If you open a page of a video site and don't have
it, Velic offers to download it from
[its own releases](https://github.com/yt-dlp/yt-dlp/releases). It is in the public
domain (the Unlicense).

**VLC.** Velic began as a rebuild of how VLC media player behaves, and keeps its
volume steps, speed steps and shortcuts. The equalizer preset values come from
VLC, which is free software under the GNU GPL, version 2 or later. VLC and
VideoLAN are trademarks of the VideoLAN organisation, which hasn't made or
endorsed Velic.

**IINA.** The shortcut set named after it follows IINA's default keys. No code of
IINA is in Velic, and its developers haven't made or endorsed Velic.

---

The licence of the Inter font:

```
Copyright (c) 2016 The Inter Project Authors (https://github.com/rsms/inter)

This Font Software is licensed under the SIL Open Font License, Version 1.1.
This license is copied below, and is also available with a FAQ at:
http://scripts.sil.org/OFL

-----------------------------------------------------------
SIL OPEN FONT LICENSE Version 1.1 - 26 February 2007
-----------------------------------------------------------

PREAMBLE
The goals of the Open Font License (OFL) are to stimulate worldwide
development of collaborative font projects, to support the font creation
efforts of academic and linguistic communities, and to provide a free and
open framework in which fonts may be shared and improved in partnership
with others.

The OFL allows the licensed fonts to be used, studied, modified and
redistributed freely as long as they are not sold by themselves. The
fonts, including any derivative works, can be bundled, embedded,
redistributed and/or sold with any software provided that any reserved
names are not used by derivative works. The fonts and derivatives,
however, cannot be released under any other type of license. The
requirement for fonts to remain under this license does not apply
to any document created using the fonts or their derivatives.

DEFINITIONS
"Font Software" refers to the set of files released by the Copyright
Holder(s) under this license and clearly marked as such. This may
include source files, build scripts and documentation.

"Reserved Font Name" refers to any names specified as such after the
copyright statement(s).

"Original Version" refers to the collection of Font Software components as
distributed by the Copyright Holder(s).

"Modified Version" refers to any derivative made by adding to, deleting,
or substituting -- in part or in whole -- any of the components of the
Original Version, by changing formats or by porting the Font Software to a
new environment.

"Author" refers to any designer, engineer, programmer, technical
writer or other person who contributed to the Font Software.

PERMISSION AND CONDITIONS
Permission is hereby granted, free of charge, to any person obtaining
a copy of the Font Software, to use, study, copy, merge, embed, modify,
redistribute, and sell modified and unmodified copies of the Font
Software, subject to the following conditions:

1) Neither the Font Software nor any of its individual components,
in Original or Modified Versions, may be sold by itself.

2) Original or Modified Versions of the Font Software may be bundled,
redistributed and/or sold with any software, provided that each copy
contains the above copyright notice and this license. These can be
included either as stand-alone text files, human-readable headers or
in the appropriate machine-readable metadata fields within text or
binary files as long as those fields can be easily viewed by the user.

3) No Modified Version of the Font Software may use the Reserved Font
Name(s) unless explicit written permission is granted by the corresponding
Copyright Holder. This restriction only applies to the primary font name as
presented to the users.

4) The name(s) of the Copyright Holder(s) or the Author(s) of the Font
Software shall not be used to promote, endorse or advertise any
Modified Version, except to acknowledge the contribution(s) of the
Copyright Holder(s) and the Author(s) or with their explicit written
permission.

5) The Font Software, modified or unmodified, in part or in whole,
must be distributed entirely under this license, and must not be
distributed under any other license. The requirement for fonts to
remain under this license does not apply to any document created
using the Font Software.

TERMINATION
This license becomes null and void if any of the above conditions are
not met.

DISCLAIMER
THE FONT SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND,
EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO ANY WARRANTIES OF
MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT
OF COPYRIGHT, PATENT, TRADEMARK, OR OTHER RIGHT. IN NO EVENT SHALL THE
COPYRIGHT HOLDER BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY,
INCLUDING ANY GENERAL, SPECIAL, INDIRECT, INCIDENTAL, OR CONSEQUENTIAL
DAMAGES, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING
FROM, OUT OF THE USE OR INABILITY TO USE THE FONT SOFTWARE OR FROM
OTHER DEALINGS IN THE FONT SOFTWARE.
```
