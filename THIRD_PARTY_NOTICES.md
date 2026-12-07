# Third-party notices

Video Trimmer itself is MIT-licensed (see `LICENSE`). Release packages also contain:

## FFmpeg (ffmpeg.exe, ffprobe.exe, ffplay.exe and the av*/sw* DLLs)

- License: **GNU Lesser General Public License v2.1 or later** (LGPL build: no GPL or non-free components).
  The full license text is in `FFMPEG_LICENSE.txt` next to these files.
- Build: FFmpeg-Builds "win64-lgpl-shared" (https://github.com/BtbN/FFmpeg-Builds), version recorded in `FFMPEG_VERSION.txt`.
- Source code: https://ffmpeg.org/download.html and https://git.ffmpeg.org/ffmpeg.git (tag matching the version above);
  build scripts: https://github.com/BtbN/FFmpeg-Builds.
- FFmpeg is linked dynamically (separate DLLs/executables) and is not modified by this project.
  You may replace these files with your own FFmpeg build; Video Trimmer uses whatever `ffmpeg.exe` sits next to `trimmer.exe`.
- FFmpeg is a trademark of Fabrice Bellard, originator of the FFmpeg project.

Precise-cut re-encoding uses Windows' built-in Media Foundation encoders (`h264_mf`, `aac_mf`) and,
for `.webm`, libvpx (VP9, BSD) and libopus (BSD) — all included in the LGPL build above.

## Rust crates compiled into trimmer.exe

- egui / eframe — MIT OR Apache-2.0 — https://github.com/emilk/egui
- windows-rs — MIT OR Apache-2.0 — https://github.com/microsoft/windows-rs
- raw-window-handle — MIT OR Apache-2.0 OR Zlib
- plus their transitive dependencies (MIT / Apache-2.0 / Zlib / BSD style); see `Cargo.lock`.

## Fonts and icons

Segoe UI Variable, Segoe Fluent Icons and Malgun Gothic are loaded from the user's Windows installation at runtime;
they are not redistributed.
