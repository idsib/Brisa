# <img src="Brisa.svg" width="48" alt=""> Brisa

A native desktop app for saving public video, audio and animated GIFs. Brisa uses Rust and GPUI for the interface, yt-dlp for extraction and FFmpeg for media processing. No browser shell or intermediary service.

**[Download a release](https://github.com/idsib/Brisa/releases/latest)** · [Builds](https://github.com/idsib/Brisa/actions/workflows/native.yml) · [Changelog](CHANGELOG.md)

![Brisa showing video quality options on macOS](docs/preview.png)

## Install

Choose the package for your processor from **Assets** on the [latest release](https://github.com/idsib/Brisa/releases/latest).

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
2. Choose **Highest** for automatic quality, a specific resolution, or **Audio** for original audio, MP3 or AAC. **Advanced** exposes container and preferred codec or audio bitrate. Source format, codecs, FPS, bitrate and estimated transfer size appear when available. Estimates can differ from the final file, especially for extracted audio.
3. Pick a destination and start the download. The progress bar shows speed and ETA when reported by the transfer engine. **Esc** cancels the job and clears pending links without deleting completed files. Use **Retry** after a failure.
4. A queue reuses the first selection. Choose **Highest** for mixed resolutions. Multi-video posts pause the queue for review: click a number to preview it, then **Exclude** or **Include** to change the checked set. All checked items use the same settings.

Switch between English and Spanish under **Appearance → Language**. History is off by default. Only save media you have permission to download. Private, live and DRM-protected content is not supported.

### Public X posts

Brisa accepts X and Twitter status links, video embeds and `/video/N` links. Positions count photos as well as videos. Direct media takes priority. For posts without video, Brisa follows a single unambiguous public quote, repost, reply parent or linked post, visiting at most four posts. It stops on cycles or conflicting references rather than guessing.

**Animated GIFs** are identified by X's `animated_gif` metadata or, when the type is missing, its dedicated `video.twimg.com/tweet_video/` MP4 path. Silence alone never triggers conversion. Brisa converts the served video to a looping `.gif` at source dimensions using an adaptive palette. GIF limits colors to 256 per palette and timing to hundredths of a second. The output can be much larger than the MP4; the transfer estimate is not the GIF size. This converts the rendition available from X, not the original upload.

The Rust resolver reads the public post response from yt-dlp in memory and can fall back to X's syndication endpoint. Neither endpoint is guaranteed to be available. Brisa does not send links to a Cobalt instance. A short-lived, in-memory preview cache holds up to eight results for 90 seconds. A selected X item uses its own metadata during transfer, not the post's first video.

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

For a native layout and cancellation check, set `BRISA_QA_PREVIEW` to a public video URL and run `cargo run --release --features qa --locked` with the media tools installed. The check exercises the compact and regular windows and, when available, the multi-video picker.

### Engineering references

The X implementation is independent Rust code. [Cobalt's Twitter service](https://github.com/imputnet/cobalt/blob/a636575b09de1fc55d9b8cd98cac88f5f2f16b42/api/src/processing/services/twitter.js) (AGPL-3.0) was studied for media selection and fallback behavior. [Blood](https://github.com/anomalyco/blood/tree/40adadc7f2504ed7b56e60fa5e7e97195cbdb041) (MIT) is a separate pre-alpha systems language, not a Rust style or configuration format. Brisa uses Rust equivalents of scoped concurrency and replaceable data sources for deterministic resolver tests. Neither project is a build or runtime dependency.

## License

This repository does not specify a license for Brisa. Public source access does not grant a general right to reuse or redistribute it. Third-party components retain their own licenses.

## Release verification

Tag pushes build unsigned packages for all five native targets. For a release, sign the downloaded CI artifacts locally and upload them to a draft GitHub release. Dispatch the **Verify signed release** workflow with the tag as input; it checks version consistency, `SHA256SUMS` and every signature against `src/release.pem` before publishing the draft as stable and latest. The signing key is never uploaded to the repository or Actions.
