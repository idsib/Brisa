# Brisa changelog

## [1.23.0](https://github.com/idsib/Brisa/releases/tag/v1.23)

- Reduce startup time and idle memory by skipping unnecessary icon application and bundle writes at launch.
- Cache validated component metadata to avoid rehashing hundreds of megabytes on every download session while preserving full verification on first use and when files change.
- Enable full LTO for a smaller release binary and lower memory footprint.
- Keep the adaptive transfer plan, refined UI, accessibility improvements and optimized animated progress feedback.

## [1.22.0](https://github.com/idsib/Brisa/releases/tag/v1.22)

- Remove the mascot and its assets; show the Brisa logo with a download badge when a download completes.
- Improve download throughput with an adaptive transfer plan that balances parallel connections against CPU cores and active downloads, plus better network retry and aria2c settings.
- Redesign the UI with a cleaner sidebar, responsive queue header, section descriptions and consistent hover and focus states.
- Add an animated progress bar that respects reduced motion, uses status-aware colors and stays idle when not downloading.
- Center destructive `×` buttons and restore the Brisa logo on completion.
- Improve accessibility roles, focus contrast and toolbar labels while removing duplicated button styling.
- Use sound-wave imagery for the audio section and the audio preview state.

## [1.21.0](https://github.com/idsib/Brisa/releases/tag/v1.21)

- Resolve `yt-dlp`, `ffmpeg`, `ffprobe` and `deno` portably from the executable directory, `bin/`, `tools/`, macOS resources and `PATH`.
- Remove hardcoded local tool paths, direct `sha2` duplication, duplicate local build packages and unnecessary release-size overhead.
- Throttle progress updates and reduce preview retries for lower CPU usage and a lighter binary.
- Skip redundant component hashing on startup while preserving full verification when a download session starts or components are checked manually.
- Run all five previously ignored integration tests by default with safe opt-in guards.
- Add the Chao-inspired air mascot, refined link cache limits and local UI micro-optimizations.

## [1.20.0](https://github.com/idsib/Brisa/releases/tag/v1.20)

- Replace Spotify with YouTube Music support for songs, albums and playlists, including metadata, covers and playlist order.
- Speed up reading links with lower-latency extractor timeouts, normalized cache keys, asynchronous background extraction and smoother multi-item downloads.
- Add a video-without-audio option that copies the video stream whenever possible instead of re-encoding it.
- Add an original Brisa chibi mascot with a subtle completion animation and downloaded check badge.

## [1.19.0](https://github.com/idsib/Brisa/releases/tag/v1.19.0)

- Redesign the sidebar as a minimal X-style navigation rail with pill items, subtle hover and filled active icons on accent circles.
- Keep responsive/compact sidebar behavior and the native GPUI architecture.

## [1.18.0](https://github.com/idsib/Brisa/releases/tag/v1.18.0)

- Refine responsive sidebar breakpoints and active navigation styling while preserving the native GPUI layout and visual identity.
- Keep the optimized release profile (O3, thin LTO, single codegen unit), lazy accessibility publishing and bounded thumbnail work for smooth high-refresh rendering.

## [1.17.0](https://github.com/idsib/Brisa/releases/tag/v1.17.0)

- Add photo posts and carousel/gallery support: image tracks are detected, carousel entries are expanded as selectable media, and photos are downloaded without video/audio conversion.
- Keep responsive rounded link cards and truncation/tooltips for long URLs.

## [1.16.0](https://github.com/idsib/Brisa/releases/tag/v1.16.0)

- Add 8K (4320p) video, WebM container, Opus and OGG audio outputs, and a video-without-audio mode.
- Add optional subtitle saving (manual and automatic, converted to SRT) alongside downloads.
- Expand compatible public services with Vimeo, Dailymotion, Twitch, Reddit, Pinterest and Streamable.
- Keep the responsive rounded link composer and staged cards with truncation and hover tooltips.

## [1.15.0](https://github.com/idsib/Brisa/releases/tag/v1.15.0)

- Let **Edit** configure video quality, audio mode and audio format per staged link, with an optional apply-to-all checkbox and a batch options panel for all links.
- Refine checkboxes and truncate long URLs with full hover tooltips while keeping the existing opaque title bar and minimal translucency.
- Keep per-link download options when a single link opens the preview or when links are queued.
- Make the link composer and staged link cards adapt to narrow windows without horizontal overflow, use fully truncated URL rows with hover tooltips, and enable thin LTO, single codegen unit and O3 for faster release builds.

## [1.14.0](https://github.com/idsib/Brisa/releases/tag/v1.14.0)

- Redesign the main interface around a cleaner, minimal composer with an expandable input, understated Liquid Glass actions and a staged link list.
- Detect links automatically from mixed pasted text without separators, identify their platform, validate and deduplicate them, and show a live counter with editable and removable rows.
- Support dropping text files with links and pasting large batches, while deferring all remote lookups, previews and downloads until **Download** is pressed.

## [1.13.0](https://github.com/idsib/Brisa/releases/tag/v1.13.0)

- Add Spotify support for tracks, albums and playlists through Spotify's public embed metadata, keeping titles, artists, covers and playlist order. Audio uses the official 30-second previews Spotify provides; DRM is never bypassed and no private credentials are required.
- Add uncompressed WAV PCM output to the audio formats. Existing PCM is copied without re-encoding, lossless sources become 24-bit PCM and lossy sources become 16-bit PCM.
- Improve download throughput with higher adaptive fragment concurrency, 16 MiB HTTP chunks and extra retries, while keeping buffer use and concurrency bounded.
- Canonicalize Spotify links for cache hits and duplicate detection, and cache Spotify embed metadata for ten minutes.

## [1.12.1](https://github.com/idsib/Brisa/releases/tag/v1.12.1)

- Keep the loaded preview or completed download on screen when additional links are added: new URLs are queued and processed immediately instead of clearing the current content.
- Give the main content area a very subtle translucent, theme-adaptive background while the title bar and sidebar stay completely opaque across Light, Dark and AMOLED themes, with understated Liquid Glass buttons.
- Make update checks more reliable with GitHub API fallback, stable-release filtering and automatic retries for metadata and asset downloads.

## [1.12.0](https://github.com/idsib/Brisa/releases/tag/v1.12.0)

- Add secure in-app updates on Windows, Linux and macOS: version detection from the GitHub Releases API, platform-specific downloads with progress, explicit user confirmation, SHA-256 checksum and RSA signature verification, atomic installation and rollback.
- Add a persistent Pure Black AMOLED theme (#000000) and apply BloodHeroUI-inspired semantic color tokens, focus contrast and layout spacing to the GPUI interface.
- Speed up loading with a bounded thumbnail memory cache, a canonical preview cache and a shared HTTP client for component downloads.
- Add Bun build hooks that clean project caches, temporary files and generated artifacts before every build and release while preserving sources, configuration and user data.
- Translate all earlier GitHub release notes to English and publish verified binaries, installers, checksums and signatures for every supported platform.

## [1.11.3](https://github.com/idsib/Brisa/releases/tag/v1.11.3)

- Restore the original public release-signing anchor so Brisa 1.11.1 can verify and install the update automatically. Packages are signed with the original release identity.
- Pin the release identity in tests and release verification so an accidental key change fails before publication. Installs of 1.11.2 carry a different anchor and need a manual update to 1.11.3.

## [1.11.2](https://github.com/idsib/Brisa/releases/tag/v1.11.2)

- Install the official unpacked yt-dlp runtime on Intel Macs so previews and batches no longer unpack a new runtime on every call. Verify the launcher and complete runtime, reuse installed files safely, and include the Windows yt-dlp fix from 1.11.1.

## [1.11.1](https://github.com/idsib/Brisa/releases/tag/v1.11.1)

- Fix the real cause of “Couldn’t start yt-dlp” on Windows: yt-dlp output is now read as bytes and decoded lossily, so non-UTF-8 lines from Windows code pages no longer close the pipe and crash yt-dlp while printing its final result. Verified with an end-to-end download test on Windows CI.

## [1.11.0](https://github.com/idsib/Brisa/releases/tag/v1.11.0)

- Fix the false “Couldn’t start yt-dlp” error on Windows: benign PyInstaller warnings no longer hide the real download error, component probes allow for slow first launches, yt-dlp runs with its components on PATH and UTF-8 output, and downloads retry component installation automatically when the engine is missing.
- Navigate the settings tabs circularly with the Up and Down arrow keys in the visual sidebar order on Windows, macOS and Linux.

## [1.10.2](https://github.com/idsib/Brisa/releases/tag/v1.10.2)

- Keep the selected macOS application icon on the installed Brisa app so the Dock and Launchpad show it after quitting.

## [1.10.1](https://github.com/idsib/Brisa/releases/tag/v1.10.1)

- Add selectable Brisa application icons for the macOS Dock (original, light, dark and monochrome).

## [1.10.0](https://github.com/idsib/Brisa/releases/tag/v1.10.0)

- Enqueue pasted batches automatically and accept more links while the queue is running.
- Reorder pending jobs and see per-download size and file verification state in a virtualized queue.
- Reuse inspected metadata and one verified component session per job; limit progress refreshes and fetch thumbnails independently of download updates.

## [1.9.1](https://github.com/idsib/Brisa/releases/tag/v1.9.1)

- Fix the queue's "Nueva descarga" button so it returns to the link field even while downloads are active or queued, allowing more links to be added at any time.

## [1.9.0](https://github.com/idsib/Brisa/releases/tag/v1.9.0)

- Add a parallel download queue for pasting multiple links at once, with per-item thumbnails, titles, progress, percentage, speed, ETA and status.
- Support cancelling, retrying and removing individual jobs, configurable concurrency from 1 to 6, and overall queue progress.
- Read structured yt-dlp progress without blocking the GPUI interface, coalescing UI updates to visible changes.
- Keep single-link previews, batch quality choices and existing download formats.

## [1.8.0](https://github.com/idsib/Brisa/releases/tag/v1.8.0)

- Unify automatic detection, installation, verification, atomic activation and repair of yt-dlp, FFmpeg, FFprobe and Deno across Windows x64, macOS Intel, macOS Apple Silicon and Linux x64/ARM64.
- Add package and executable checksum checks, version health checks, retries, interrupted-update recovery and a repair path that leaves intact files untouched.
- Run the complete installation and repair cycle from fresh profiles against the packaged macOS, Windows and Linux applications in native CI.
- Simplify Updates to one automatic workflow for components while retaining signed app updates on Intel Macs.

## [1.7.0](https://github.com/idsib/Brisa/releases/tag/v1.7.0)

- Introduce the vector Brisa wordmark in light and dark themes and bundle Inter locally.
- Add keyboard navigation, visible focus, responsive controls and native screen-reader semantics.
- Verify and install pinned yt-dlp, FFmpeg, FFprobe and Deno components automatically on Windows x64 and Linux x64/ARM64.
- Refresh the English README and accessibility documentation.

## [1.6.0](https://github.com/idsib/Brisa/releases/tag/v1.6.0)

- Use native macOS menus and keep downloads running when the window closes.
- Refresh the blue Brisa icon and fill the Windows icon canvas at small sizes.

## [1.5.0](https://github.com/idsib/Brisa/releases/tag/v1.5.0)

- Save X animations as real looping GIFs with an adaptive FFmpeg palette. Ordinary silent videos remain videos.
- Preview and select multiple items from a post. Resolve indexed links, embeds, cards and unambiguous public references without downloading unrelated items.
- The new app icon pairs a white download arrow with a curling breeze on Brisa's original blue gradient.
- Review quality, codecs, bitrate, estimated transfer size and queue progress in a responsive layout with optional motion.
- Reuse recent previews and HTTP connections, deduplicate downloads and check components concurrently on Intel Macs.
- Update the Intel SHA-256 dependency and verify the signed component catalog and complete checksum list before publication.

## [1.4.1](https://github.com/idsib/Brisa/releases/tag/v1.4.1)

- Fixed phantom scrolling and overflow when resizing or switching modes. Previews show a thumbnail, title, duration, formats and quality.
- Safely replace links during extraction and handle idle, loading, ready and error states more predictably.
- Added English documentation, native CI for macOS, Windows and Linux, and signature verification before publication.

## [1.4](https://github.com/idsib/Brisa/releases/tag/v1.4)

- Resizable window with compact navigation, embedded icons and English or Spanish settings.
- Link queue, parallel fragments, retry backoff, optional aria2c and direct saving of compatible files.
- Native builds for macOS Intel and Apple Silicon, Windows x64 and Linux x64/ARM64. Intel Macs retain built-in updates; other platforms use system dependencies.

## [1.3](https://github.com/idsib/Brisa/releases/tag/v1.3)

- Stable window with logo, sidebar, destination and settings accessible from the download screen.
- Install and update FFmpeg, FFprobe and Deno manually or at startup without rebuilding the app. Public packages exclude these binaries and yt-dlp.
- Check GitHub Releases directly and verify signatures, identity and version before replacing the app.
- Preserve existing preferences. New automatic checks and installations require separate consent.

## [1.2](https://github.com/idsib/Brisa/releases/tag/v1.2)

- Manual and automatic yt-dlp updates with OpenPGP signature and engine verification.

## [1.1](https://github.com/idsib/Brisa/releases/tag/v1.1)

- Persistent settings, track and resolution selection, privacy and accessibility.

## [1.0](https://github.com/idsib/Brisa/releases/tag/v1.0)

- First local release for Intel Macs. Preview, video and audio downloads, cancellation and retry.

The first three tags are preserved local sources imported in order. There was no earlier Git history. Dates reflect import, not development. The shared logo and packaging script were checked against the original project files. Historical packages were for local use; only the sources are published, not third-party binaries.
