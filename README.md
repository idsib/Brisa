<h1 align="center">
  <img src="Brisa.svg" width="68" align="middle" alt="">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="icons/wordmark-dark.svg">
    <img src="icons/wordmark-light.svg" width="184" align="middle" alt="Brisa">
  </picture>
</h1>

<p align="center">
  Save public video, audio, photos and animated GIFs directly to your desktop.<br>
  <a href="https://github.com/idsib/Brisa/releases/latest"><strong>Download Brisa</strong></a> ·
  <a href="CHANGELOG.md">What's new</a> ·
  <a href="https://github.com/idsib/Brisa/actions/workflows/native.yml">Native builds</a>
</p>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/preview-dark.png">
  <img src="docs/preview.png" width="100%" alt="Brisa on macOS, with a link field, Paste button and destination folder">
</picture>

## Get started

1. Paste one or more links with **⌘V** or **Ctrl+V**, or drop a text file containing links. Brisa extracts the links from mixed text, identifies the platform, validates each one, removes duplicates and stages them below the input with a counter.
2. Edit or remove any staged link and configure its video quality, audio mode and audio format individually or with **Batch options**, then press **Download**. A single link opens the preview first so you can pick a resolution or switch to **Audio** for the original track, MP3, AAC or WAV; a batch is queued directly. Nothing is fetched remotely until you press Download. Set the destination in Settings before downloading. YouTube Music songs, albums and playlists are supported with metadata, covers and playlist order preserved through yt-dlp.
3. In the queue, paste or add more links while downloads are running; they are queued without replacing the current view.

Each entry shows its title, thumbnail, progress, speed, ETA, size when available, and status. Use the arrows to reorder waiting entries. Cancel an active item, retry a failed or cancelled one, or remove a waiting or finished item. Set concurrency to 1–6 under **Downloads → Simultaneous downloads**. Brisa verifies media before saving; cancelling or removing a queue entry does not delete files already saved.

When a download finishes, Brisa shows its original air-spirit mascot with a subtle animation and a completed check badge. Link reading runs off the UI thread with metadata extraction, normalized cache keys, background thumbnails and multi-item playlist support.

Choose **Appearance → Brisa theme** for System, Light, Dark or **AMOLED** with true black (#000000). The main content area uses a translucent theme-tinted background, while the sidebar remains opaque in every theme. On macOS, choose the Dock icon in **Appearance → Application icon** (original, light, dark or monochrome), each with a subtle native-style relief and matching live previews. The macOS DMG uses a blue Brisa installer window with the official wordmark and drag-to-Applications layout.

Brisa connects directly to YouTube, YouTube Music, Instagram, TikTok, X, Facebook and SoundCloud. It does not use browser cookies or collect analytics. History is off by default. Save only content you have permission to download. Private, live and DRM-protected media are not supported.

Settings → Video also includes **Download video without audio**. Brisa prefers video-only streams and copies the video track without re-encoding whenever the container allows it.

In Audio mode, **WAV** saves uncompressed PCM without an additional lossy step: PCM sources are copied, lossless sources are written as 24-bit PCM and lossy sources as 16-bit PCM.

## Install

Choose your processor under [release assets](https://github.com/idsib/Brisa/releases/latest). This page describes the development branch; older releases may still require separate tools.

| Platform | Package | First launch |
| --- | --- | --- |
| Windows x64 | Setup EXE or portable ZIP | Run Setup or extract the ZIP and open Brisa. |
| Linux x64 or ARM64 | AppImage or DEB | Allow the AppImage to run as a program or open the DEB in your software center. |
| macOS 15+ Intel | Intel DMG or ZIP | Move Brisa to Applications and open it. |
| macOS 15+ Apple Silicon | arm64 DMG or ZIP | Move Brisa to Applications and open it. |

**Every platform** installs yt-dlp, FFmpeg, FFprobe and Deno automatically in your user profile; no terminal or administrator account is required. On launch, Brisa checks the installed files against its built-in catalog, reuses intact components, downloads missing or damaged ones over HTTPS and verifies every package and executable checksum. Each component is then executed for a version health check before the whole set is activated atomically. Failed downloads are retried, incomplete updates keep the previous working files, and a missing or damaged component is repaired automatically the next time Brisa opens. **Updates → Check and repair** runs the same check on demand. New Brisa builds carry updated component pins. Optional aria2c is used only if enabled and available.

On Intel Macs, Brisa installs the official `yt-dlp_macos.zip` once instead of unpacking a new runtime for every preview and download. The first upgrade requires internet access and about 94 MiB of additional installed space. Brisa verifies the launcher and the complete `_internal` directory before use. No system Python is required.

Linux requires a Vulkan-capable X11 or Wayland desktop on Ubuntu 24.04 or a compatible system. AppImage also needs FUSE.

Brisa resolves managed components first, then falls back to `yt-dlp`, `ffmpeg`, `ffprobe` and `deno` found on `PATH` or in portable locations relative to the executable (`bin/`, `tools/`, and macOS `Contents/Resources/`). No hardcoded local paths are required.

**In-app updates** are available on every platform through **Updates → Application**. Brisa reads the latest stable release from the GitHub Releases API, selects the package for the current platform, asks for confirmation, downloads it with progress, verifies its SHA-256 checksum and RSA signature with the built-in public key, and replaces the installation atomically. If validation fails after the swap, the previous version is restored. Updates apply to macOS `.app` bundles, Windows installations and portable folders, and Linux AppImages. A Linux `.deb` installation is system-managed, so update it from the distribution package instead.

## Make it yours

- **Appearance** switches between English and Spanish and between light, dark and system themes.
- **Accessibility** offers larger text, higher contrast and reduced motion. Use **Tab** and **Shift+Tab** to move, **Enter** or **Space** to activate a control, and **Esc** to leave settings. The app exposes controls and progress to native accessibility services.
- **Privacy** can hide the current link. Optional history stores only the last ten titles.
- **macOS** keeps downloads running when you close the window. Reopen it from the Dock or press **⌘0**. Use **⌘,** for settings, **⇧⌘O** for the destination and **⌘J** for the queue.

## Build

Brisa uses Rust, GPUI and AccessKit. Install stable Rust, Python 3.11+ and your platform's native compiler. See the [workflow](.github/workflows/native.yml) for system libraries. Media tests use `yt-dlp`, `ffmpeg` and `ffprobe` on `PATH`.

```sh
cargo fmt --check
cargo clippy --release --locked --all-targets
cargo test --release --locked
cargo build --release --locked
```

Run `sh package.sh --no-build` on macOS, `pwsh -File packaging/windows.ps1` on Windows (Inno Setup 6), or `sh packaging/linux.sh` on Linux. Packages go to `target/dist`.

Bun build hooks clean generated artifacts before every build or release while preserving sources, configuration and user data:

```sh
bun run build   # clean target, dist, caches and temporary files, then cargo build --release
bun run release # clean, build and produce platform packages
bun test scripts/clean.test.ts
```

The cleanup allowlist covers `target`, `dist`, `.cache`, `.bun-cache`, `tmp` and transient `.brisa-*` directories; tracked source, packaging, tests, configuration and any other user data stay untouched. Bun is optional for contributors who only run Cargo.

<details>
<summary>Release verification and licenses</summary>

For an Intel yt-dlp update, pin the official ZIP and launcher SHA-256 values in `src/component_pins.rs`. The runtime pin is the SHA-256 of all `_internal` entries (including directories) sorted by path bytes. Each record contains its relative path without a trailing slash, a NUL byte, then `d` for a directory, `x` for an executable or `f` for a data file. For files, append the lowercase hexadecimal SHA-256 of the contents. Do not include line breaks.

Tag builds produce unsigned packages. Maintainers sign locally, upload to a draft and run **Verify signed release** to check versions, hashes and signatures before publication. Never upload the signing key. Verify a downloaded package with a trusted copy of the [public key](src/release.pem):

```sh
openssl dgst -sha256 -verify release.pem -signature FILE.sig FILE
```

These signatures are not Apple notarization or Windows Authenticode.

The interface uses semantic color, surface, border and focus tokens inspired by [BloodHeroUI](https://github.com/Porabuild/BloodHeroUI). BloodHeroUI is a component library for the Blood language, not a Rust/GPUI dependency, so Brisa keeps its GPUI stack and applies only compatible token principles; see [docs/design-tokens.md](docs/design-tokens.md).

The [icon](Brisa.svg) and wordmark are vector artwork. [Inter](https://fonts.google.com/specimen/Inter) is bundled locally under the [SIL Open Font License](fonts/OFL.txt). Third-party components retain their own licenses. This repository does not grant a general license to reuse or redistribute Brisa.

</details>
