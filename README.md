# <img src="icons/Brisa.png" alt="" width="44" align="center"> Brisa

A native desktop app for saving public video and audio. Brisa uses Rust and GPUI for the interface, yt-dlp for extraction and FFmpeg for media processing. No browser shell or intermediary service.

**[Download a release](https://github.com/idsib/Brisa/releases/latest)** · [Builds](https://github.com/idsib/Brisa/actions/workflows/native.yml) · [Changelog](CHANGELOG.md)

![Brisa’s new download screen on macOS](docs/preview.png)

## Install

Choose the package for your processor from **Assets** on the [latest release](https://github.com/idsib/Brisa/releases/latest). The screenshot shows the development version; release features may differ.

| Platform | Package | Setup |
| --- | --- | --- |
| macOS 15+ · Apple Silicon | arm64 DMG or ZIP | Move Brisa to Applications. Install tools with `brew install yt-dlp ffmpeg deno`. |
| macOS 15+ · Intel | Intel DMG or ZIP | Move Brisa to Applications, open it and choose **Install components**. |
| Windows · x64 | Setup EXE or portable ZIP | Run Setup or extract the ZIP. Install `yt-dlp.yt-dlp`, `Gyan.FFmpeg` and `DenoLand.Deno` separately with `winget install --id PACKAGE`. |
| Linux · x64 or ARM64 | DEB or AppImage | On Ubuntu 24.04 or compatible systems, install the DEB with `sudo apt install ./FILE.deb` or mark the AppImage executable. Use a Vulkan-capable desktop with X11 or Wayland. |

Except on Intel Macs, install current versions of **yt-dlp, ffmpeg, ffprobe and deno** and make them available on the app's `PATH`. FFprobe normally comes with FFmpeg. Restart Brisa after changing `PATH`. If Finder cannot see Homebrew tools, launch the app's `Contents/MacOS/Brisa` executable from a shell that can. AppImage requires FUSE or `--appimage-extract-and-run`. Optional `aria2c` support is available for direct transfers.

Release assets include checksums and detached signatures. To check a package with a trusted copy of the [public key](src/release.pem), run `openssl dgst -sha256 -verify release.pem -signature FILE.sig FILE`. These signatures are not Apple notarization or Windows Authenticode.

## Use

1. Paste a public link with **⌘V** on macOS or **Ctrl+V** elsewhere. Supported sources include YouTube, Instagram, TikTok, X, Facebook and SoundCloud. Paste up to 50 links, one per line, to queue them.
2. Choose a video resolution or select **Audio** for original audio, MP3 or AAC. Available tracks depend on the source. Pick a destination and start the download.
3. A queue reuses the first selection. Choose **Highest** for mixed resolutions. **Esc** cancels the current job and clears pending links without deleting completed files.

Switch between English and Spanish under **Appearance → Language**. History is off by default. Only save media you have permission to download. Private, live and DRM-protected content is not supported.

### macOS menu bar

The native menus follow the app language. Choose **Brisa → Settings…** (⌘,) or **Check for Updates…**. Intel Macs can verify and install updates in Settings; Apple Silicon uses the official releases page.

| Task | Shortcut |
| --- | --- |
| New download · Choose download folder | ⌘N · ⇧⌘O |
| Select the link · Cut · Copy · Paste | ⌘A · ⌘X · ⌘C · ⌘V |
| Start download · Cancel current task | ⌘D · ⌘. |
| Toggle pending queue · Show history if enabled | ⌘J · ⇧⌘H |
| Show saved file in Finder · Open downloads folder | ⌘R · ⌥⌘L |
| Return from settings · Toggle full screen | ⌘1 · ⌃⌘F |
| Minimize · Close window · Show Brisa | ⌘M · ⌘W · ⌘0 |

Closing the window keeps the queue running. Click the Dock icon or choose **Window → Show Brisa** to return. **Quit Brisa** (⌘Q) asks before cancelling an active task.

## Build from source

Use stable Rust (edition 2024), Python 3.11+ and a native compiler: Xcode Command Line Tools, Visual Studio C++ Build Tools or a Linux build toolchain. See the [native workflow](.github/workflows/native.yml) for platform libraries. The media tests need `yt-dlp`, `ffmpeg` and `ffprobe` on `PATH`.

```sh
git clone https://github.com/idsib/Brisa.git
cd Brisa
cargo fmt --check
cargo clippy --locked
cargo test --locked
cargo build --release --locked
```

The executable is in `target/release`. To package it on the target platform, run `sh package.sh --no-build` on macOS, `pwsh -File packaging/windows.ps1` on Windows (Inno Setup 6), or `sh packaging/linux.sh` on Linux. Packages go to `target/dist`.

The interface and Linux packages use [Brisa.svg](Brisa.svg). After changing the master, run `python3 packaging/icons.py` on macOS to regenerate the [PNG](icons/Brisa.png), [ICNS](icons/Brisa.icns) and [ICO](icons/Brisa.ico) used by the README, app bundles and installers.

The white curl forms a lowercase **b** on Brisa blue (`#295fcd`). The ICO uses the blue rectangle as its viewport, without the Mac's transparent outer margin. Its 15 frames include 24, 30, 36 and 48 px for the Windows taskbar at 100–200% scaling. Keep the application icon at resource ID 1: GPUI loads it for the window, and the Start menu shortcut uses the executable's icon.

## License

This repository does not specify a license for Brisa. Public source access does not grant a general right to reuse or redistribute it. Third-party components retain their own licenses.

## Release verification

Tag pushes build unsigned packages for all five native targets. For a release, sign the downloaded CI artifacts locally and upload them to a draft GitHub release. Dispatch the **Verify signed release** workflow with the tag as input; it checks version consistency, `SHA256SUMS` and every signature against `src/release.pem` before publishing the draft as stable and latest. The signing key is never uploaded to the repository or Actions.
