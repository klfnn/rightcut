<p align="center"><img src="assets/logo256.png" width="96" alt=""></p>

<h1 align="center">Video Trimmer</h1>

<p align="center">Trim a video straight from its right-click menu on Windows · <a href="README.ko.md">한국어</a></p>

![Video Trimmer](docs/screenshot-en.png)

## Download

Get it from the [**latest release**](../../releases/latest).

- `VideoTrimmer-Setup-x.y.z-x64.exe`: installer. No admin rights needed.
- `VideoTrimmer-x.y.z-portable-x64.zip`: unzip and run `trimmer.exe` once; it asks whether to add the right-click entry.

FFmpeg is bundled, so there is nothing else to install. Requires Windows 10 1809 or later, x64.

> **SmartScreen warning:** releases are not code-signed yet, so Windows may show "Windows protected your PC".
> Click **More info → Run anyway**. You can check the files against `SHA256SUMS.txt` in the release.

## Usage

1. Right-click a video (mp4, mkv, mov, avi, webm, m4v, wmv, flv, ts) and choose **Trim video**.
   On Windows 11 it is under **Show more options** (Shift+F10).
2. Drag the handles at both ends of the timeline to pick the part to keep. Preview with the play button or Space.
3. Click **Apply trim**. By default it saves `name_trim.mp4`; turn on **Overwrite original** to replace the file.

| Option | What it does |
|---|---|
| Precise cut off (default) | Stream copy, done in seconds. The start snaps to the nearest keyframe. |
| Precise cut on | Re-encodes to cut on the exact frame. Slower. |

The UI follows your Windows language settings (Korean or English). Set `TRIMMER_LANG=ko|en` to override.

Command line:

```powershell
trimmer.exe --trim input.mp4 12.5 40 [--accurate]   # keep 12.5 s–40 s as input_trim.mp4
trimmer.exe --install                               # add the right-click entry
trimmer.exe --uninstall                             # remove it
```

## Uninstall

Settings → Apps → Installed apps → **Video Trimmer** → Uninstall. For the portable version, run `trimmer.exe --uninstall` and delete the folder.

## Build

Needs Rust (stable) 1.85+.

```powershell
cargo build --release --workspace
```

- `app/`: `trimmer.exe` (egui UI, Fluent style, Mica backdrop)
- `menu/`: `IExplorerCommand` DLL for the Windows 11 top-level menu (not shipped until releases are signed)

To build release packages you need [Inno Setup 6](https://jrsoftware.org/isinfo.php) and a `win64-lgpl-shared` zip from [FFmpeg-Builds](https://github.com/BtbN/FFmpeg-Builds/releases):

```powershell
.\scripts\package.ps1 -FfmpegZip C:\path\ffmpeg-n8.1-latest-win64-lgpl-shared-8.1.zip
```

This writes the installer, the portable zip and `SHA256SUMS.txt` to `dist\`. The script refuses GPL builds and runs a trim test (`scripts\test.ps1`) against the staged files only.

To try the Windows 11 top-level menu while developing, turn on Developer Mode and run `.\scripts\dev-install.ps1`.

## License

[MIT](LICENSE). The bundled FFmpeg is LGPL 2.1+; see [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
