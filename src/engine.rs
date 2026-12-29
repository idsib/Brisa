#[path = "gif.rs"]
mod gif;

use crate::{
    formats::{Catalog, Selection},
    settings::{RATES, Settings},
};
use async_channel::Sender;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde_json::Value;
use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread,
    time::Duration,
};

pub(crate) fn find_on_path(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let dirs = std::env::split_paths(&path);
    #[cfg(target_os = "macos")]
    let dirs = dirs.chain(["/opt/homebrew/bin", "/usr/local/bin"].map(PathBuf::from));
    dirs.filter(|dir| dir.is_absolute())
        .map(|dir| dir.join(format!("{name}{}", std::env::consts::EXE_SUFFIX)))
        .find(|path| {
            let Ok(meta) = path.metadata() else {
                return false;
            };
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                if meta.permissions().mode() & 0o111 == 0 {
                    return false;
                }
            }
            meta.is_file()
        })
}

pub(crate) fn command(exe: &Path) -> Command {
    let mut c = Command::new(exe);
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        c.process_group(0);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000);
    }
    c
}

fn terminate(child: &mut std::process::Child) {
    #[cfg(unix)]
    unsafe {
        libc::kill(-(child.id() as i32), libc::SIGKILL);
    }
    #[cfg(windows)]
    if let Some(root) = std::env::var_os("SystemRoot") {
        let _ = command(&PathBuf::from(root).join("System32/taskkill.exe"))
            .args(["/T", "/F", "/PID", &child.id().to_string()])
            .output();
    }
    let _ = child.kill();
    let _ = child.wait();
}

static DOWNLOADS: AtomicUsize = AtomicUsize::new(0);
struct Download;
impl Download {
    fn start() -> Self {
        DOWNLOADS.fetch_add(1, Ordering::Relaxed);
        Self
    }

    fn fragments(audio: bool) -> usize {
        let cpus = thread::available_parallelism().map_or(2, usize::from);
        let budget = (cpus * 3).clamp(4, 16);
        let active = DOWNLOADS.load(Ordering::Relaxed).max(1);
        (budget / active).clamp(1, if audio { 8 } else { 16 })
    }
}
impl Drop for Download {
    fn drop(&mut self) {
        DOWNLOADS.fetch_sub(1, Ordering::Relaxed);
    }
}

pub fn validate(input: &str) -> Result<bool, &'static str> {
    let invalid = "Pega un único enlace público a un vídeo o pista compatible.";
    let u = url::Url::parse(input).map_err(|_| invalid)?;
    if !matches!(u.scheme(), "http" | "https")
        || u.port().is_some()
        || !u.username().is_empty()
        || u.password().is_some()
        || input.contains(char::is_whitespace)
    {
        return Err(invalid);
    }
    let host = u.host_str().ok_or(invalid)?;
    let domain = |d: &str| host == d || host.ends_with(&format!(".{d}"));
    let parts: Vec<_> = u.path().trim_matches('/').split('/').collect();
    let has = |key: &str| u.query_pairs().any(|(k, v)| k == key && !v.is_empty());
    let sound = domain("soundcloud.com");
    let valid = if sound {
        matches!(parts.as_slice(), [_, _] | [_, _, _]) && parts[1] != "sets"
            || host == "on.soundcloud.com" && !parts[0].is_empty()
    } else if domain("open.spotify.com") || host == "play.spotify.com" {
        crate::spotify::parse(input).is_some()
    } else if domain("youtube.com") {
        (parts[0] == "watch" && has("v"))
            || matches!(parts.as_slice(), ["shorts" | "live" | "embed", _])
    } else if host == "youtu.be" {
        parts.len() == 1 && !parts[0].is_empty()
    } else if domain("x.com") || domain("twitter.com") {
        crate::twitter::normalize(input).is_some()
    } else if domain("instagram.com") {
        matches!(
            parts.as_slice(),
            ["p" | "reel" | "reels" | "tv" | "stories", _] | [_, "p" | "reel" | "stories", _]
        )
    } else if domain("facebook.com") {
        matches!(
            parts.as_slice(),
            ["reel", _] | ["share", "v" | "r", _] | [_, "videos", _, ..]
        ) || matches!(parts[0], "watch" | "video.php") && has("v")
    } else if host == "fb.watch" {
        !parts[0].is_empty()
    } else if domain("tiktok.com") {
        matches!(parts.as_slice(), [_, "video" | "photo", _] | ["t", _])
            || matches!(host, "vm.tiktok.com" | "vt.tiktok.com") && !parts[0].is_empty()
    } else if domain("vimeo.com") {
        parts
            .iter()
            .any(|p| p.chars().all(|c| c.is_ascii_digit()) && !p.is_empty())
    } else if domain("dailymotion.com") || host == "dai.ly" {
        !parts.is_empty() && parts[0] != "embed"
            || matches!(parts.as_slice(), ["embed", "video", _])
    } else if domain("twitch.tv") {
        matches!(
            parts.as_slice(),
            ["videos", _] | [_, "clip", _] | [_, "v", _]
        )
    } else if domain("reddit.com") || host == "redd.it" {
        parts
            .iter()
            .any(|p| *p == "comments" || *p == "video" || *p == "gallery")
            || matches!(parts.as_slice(), [_, _, _])
    } else if domain("pinterest.com") || host == "pin.it" {
        !parts.is_empty()
            && parts
                .iter()
                .any(|p| *p == "pin" || p.chars().all(|c| c.is_ascii_digit()))
    } else if domain("streamable.com") {
        !parts.is_empty()
    } else {
        false
    };
    if valid { Ok(sound) } else { Err(invalid) }
}

#[derive(Clone, Debug, PartialEq)]
pub struct DownloadProgress {
    pub fraction: f32,
    pub percent: u8,
    pub speed: String,
    pub eta: String,
    pub size: String,
}

impl Default for DownloadProgress {
    fn default() -> Self {
        Self {
            fraction: 0.,
            percent: 0,
            speed: "—".into(),
            eta: "—".into(),
            size: "—".into(),
        }
    }
}

pub enum Event {
    Progress(String),
    Stats(DownloadProgress),
    Preview(Arc<[Media]>),
    Saved(PathBuf),
    Error(String),
}

fn format_rate(bytes: f64) -> String {
    if !bytes.is_finite() || bytes <= 0. {
        return "—".into();
    }
    let units = ["B/s", "KiB/s", "MiB/s", "GiB/s"];
    let mut value = bytes;
    let mut unit = 0;
    while value >= 1024. && unit + 1 < units.len() {
        value /= 1024.;
        unit += 1;
    }
    format!("{value:.1} {}", units[unit])
}

pub fn format_size(bytes: f64) -> String {
    if !bytes.is_finite() || bytes <= 0. {
        return "—".into();
    }
    let units = ["B", "KiB", "MiB", "GiB"];
    let mut value = bytes;
    let mut unit = 0;
    while value >= 1024. && unit + 1 < units.len() {
        value /= 1024.;
        unit += 1;
    }
    format!("{value:.1} {}", units[unit])
}

fn format_eta(seconds: f64) -> String {
    if !seconds.is_finite() || seconds <= 0. {
        return "—".into();
    }
    let seconds = seconds.round() as u64;
    let (hours, minutes, seconds) = (seconds / 3600, (seconds % 3600) / 60, seconds % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

pub fn parse_progress(line: &str) -> Option<DownloadProgress> {
    let meta: Value = serde_json::from_str(line).ok()?;
    let number = |key: &str| meta.get(key).and_then(Value::as_f64);
    let downloaded = number("downloaded_bytes").unwrap_or(0.);
    let total = number("total_bytes")
        .or_else(|| number("total_bytes_estimate"))
        .filter(|value| *value > 0.);
    let fraction = total.map(|total| downloaded / total).or_else(|| {
        meta.get("_percent_str")
            .and_then(Value::as_str)
            .and_then(|value| {
                value
                    .trim()
                    .trim_end_matches('%')
                    .trim()
                    .parse::<f64>()
                    .ok()
            })
            .map(|value| value / 100.)
    })?;
    if !fraction.is_finite() || fraction < 0. || fraction > 1. {
        return None;
    }
    Some(DownloadProgress {
        fraction: fraction as f32,
        percent: (fraction * 100.).round() as u8,
        speed: format_rate(number("speed").unwrap_or(0.)),
        eta: format_eta(number("eta").unwrap_or(0.)),
        size: total.map(format_size).unwrap_or_else(|| "—".into()),
    })
}

#[derive(Clone)]
pub struct Media {
    pub title: String,
    pub info: String,
    pub catalog: Catalog,
    pub thumbnail: Option<String>,
    pub source: Option<Arc<Value>>,
}
impl Media {
    pub fn is_gif(&self) -> bool {
        self.catalog.is_gif()
    }
    pub fn id(&self) -> Option<&str> {
        self.source.as_ref()?["id"].as_str()
    }
}

fn previews(items: Vec<Value>, twitter: bool) -> Result<Event, String> {
    let mut result = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut expanded = Vec::new();
    for meta in items {
        if let Some(entries) = meta["entries"].as_array() {
            if entries.is_empty() || entries.len() > 12 {
                return Err(
                    "Usa un solo vídeo o pista pública sin DRM, no una lista ni un directo.".into(),
                );
            }
            for entry in entries {
                if !entry.is_null() {
                    expanded.push(entry.clone());
                }
            }
        } else {
            expanded.push(meta);
        }
    }
    for meta in expanded {
        if meta["is_live"] == true || meta["has_drm"] == true {
            return Err(
                "Usa un solo vídeo o pista pública sin DRM, no una lista ni un directo.".into(),
            );
        }
        if twitter {
            let id = meta["id"]
                .as_str()
                .filter(|s| !s.is_empty())
                .ok_or("Vista previa no disponible.")?;
            if !seen.insert(id.to_owned()) {
                continue;
            }
        }
        let (title, info) = metadata(&meta)?;
        let catalog = Catalog::parse(&meta);
        if !catalog.has_video()
            && catalog.audio(&Settings::default()).is_none()
            && !catalog.has_photo()
        {
            return Err("No hay pistas disponibles.".into());
        }
        result.push(Media {
            title,
            info,
            catalog,
            thumbnail: meta["thumbnail"].as_str().map(str::to_owned),
            source: Some(Arc::new(meta)),
        });
    }
    if result.is_empty() || result.len() > 12 {
        return Err("No hay pistas disponibles.".into());
    }
    Ok(Event::Preview(result.into()))
}

fn metadata(meta: &Value) -> Result<(String, String), String> {
    let text = |key: &str| {
        meta[key]
            .as_str()
            .unwrap_or("")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    };
    let title = text("title");
    if title.is_empty() {
        return Err("Vista previa no disponible.".into());
    }
    let duration = text("duration_string");
    let duration = match duration.parse::<u64>() {
        Ok(s) => format!("{}:{:02}", s / 60, s % 60),
        Err(_) => duration,
    };
    let info = [duration, text("extractor_key"), text("uploader")]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("  ·  ");
    Ok((title, info))
}

fn post_response(line: &str) -> Option<Value> {
    if !(100..=1_500_000).contains(&line.len()) || !line.starts_with("ey") {
        return None;
    }
    let mut json: Value = serde_json::from_slice(&STANDARD.decode(line).ok()?).ok()?;
    Some(json.pointer_mut("/data/tweetResult/result")?.take())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn media_identity_survives_equal_titles_and_format_ids() {
        let clip = |id: &str| {
            serde_json::json!({
                "id":id, "title":"Same post", "formats":[{"format_id":"mp4","ext":"mp4"}]
            })
        };
        let Event::Preview(items) = previews(vec![clip("a"), clip("a"), clip("b")], true).unwrap()
        else {
            panic!()
        };
        assert_eq!(items.len(), 2);
        assert_eq!(items[1].source.as_ref().unwrap()["id"], "b");
        assert!(previews(vec![], true).is_err());
        assert!(previews(vec![serde_json::json!({"entries":[]})], false).is_err());
        assert!(
            previews(
                vec![serde_json::json!({"title":"private","has_drm":true})],
                false
            )
            .is_err()
        );
    }
    fn media_tool(name: &str) -> PathBuf {
        find_on_path(name).unwrap_or_else(|| {
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("bin")
                .join(format!("{name}{}", std::env::consts::EXE_SUFFIX))
        })
    }

    #[test]
    fn preview_is_single_line_and_never_silently_returns_to_idle() {
        let (title, info) = metadata(&serde_json::json!({
            "title": " First\n\nsecond\r\n third ", "duration_string": "48", "uploader": "A\nB"
        }))
        .unwrap();
        assert_eq!(title, "First second third");
        assert_eq!(info, "0:48  ·  A B");
        assert!(metadata(&serde_json::json!({"title":"\n "})).is_err());
    }

    #[test]
    fn resolution_limits() {
        let bin = media_tool("yt-dlp");
        let dir = tempfile::tempdir().unwrap();
        let fixture = dir.path().join("fixture.info.json");
        for portrait in [false, true] {
            let formats: Vec<_> = [(1288, 720), (1920, 1080), (3840, 2160)]
                .into_iter()
                .map(|(long, short)| {
                    let (width, height) = if portrait {
                        (short, long)
                    } else {
                        (long, short)
                    };
                    serde_json::json!({
                        "format_id": short.to_string(), "width":width, "height":height,
                        "ext":"mp4", "vcodec":"h264", "acodec":"aac",
                        "url":format!("https://example.invalid/{short}.mp4")
                    })
                })
                .collect();
            fs::write(&fixture,serde_json::json!({
                "id":"fixture","title":"test","extractor":"test","webpage_url":"https://example.invalid/",
                "formats":formats
            }).to_string()).unwrap();
            let catalog =
                Catalog::parse(&serde_json::from_slice(&fs::read(&fixture).unwrap()).unwrap());
            for (quality, expected) in [(0, "2160"), (4, "1080"), (3, "720")] {
                let output = Command::new(&bin)
                    .args([
                        "--ignore-config",
                        "--no-plugin-dirs",
                        "--simulate",
                        "--print",
                        "format_id",
                        "-f",
                        &catalog
                            .video(&Settings::default(), quality)
                            .unwrap()
                            .selector,
                        "-S",
                        "res,vcodec:h264",
                        "--load-info-json",
                    ])
                    .arg(&fixture)
                    .output()
                    .unwrap();
                assert!(
                    output.status.success(),
                    "{}",
                    String::from_utf8_lossy(&output.stderr)
                );
                assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), expected);
            }
        }
    }
    #[test]
    fn twitter_gif_keeps_frame_times_dimensions_and_infinite_loop() {
        let meta = serde_json::json!({
            "id":"123", "title":"Clip", "extractor":"twitter", "media_type":"animated_gif",
            "formats":[{"format_id":"mp4","ext":"mp4","width":160,"height":90}]
        });
        let mut video = meta.clone();
        video["id"] = "456".into();
        video["media_type"] = "video".into();
        let Event::Preview(items) = previews(vec![meta, video], true).unwrap() else {
            panic!()
        };
        assert!(items[0].is_gif());
        assert!(!items[1].is_gif());
        let dir = tempfile::tempdir().unwrap();
        let prefs = Settings {
            folder: dir.path().into(),
            container: 2,
            ..Default::default()
        };
        assert!(items[0].catalog.audio(&prefs).is_none());
        let request = Request {
            url: String::new(),
            preview: false,
            audio: false,
            cancel: Default::default(),
            selection: items[0].catalog.video(&prefs, 0),
            prefs,
        };
        let source = dir.path().join("sample.mp4");
        let ffmpeg = media_tool("ffmpeg");
        let bin = ffmpeg.parent().unwrap();
        assert!(
            Command::new(&ffmpeg)
                .args([
                    "-v",
                    "error",
                    "-f",
                    "lavfi",
                    "-i",
                    "testsrc2=s=160x90:r=25:d=1",
                    "-vf",
                    r"select=not(eq(n\,3)+eq(n\,10))",
                    "-fps_mode",
                    "vfr",
                    "-c:v",
                    "libx264"
                ])
                .arg(&source)
                .status()
                .unwrap()
                .success()
        );
        let Event::Saved(path) = request.finish(bin, &source).unwrap() else {
            panic!()
        };
        assert_eq!(path, source.with_extension("gif"));
        let bytes = fs::read(&path).unwrap();
        assert!(bytes.starts_with(b"GIF89a"));
        let infinite = b"NETSCAPE2.0\x03\x01\0\0\0";
        assert!(bytes.windows(infinite.len()).any(|w| w == infinite));
        let out = Command::new(media_tool("ffprobe"))
            .args([
                "-v",
                "error",
                "-show_entries",
                "stream=width,height,duration,codec_name:packet=pts_time",
                "-of",
                "json",
            ])
            .arg(path)
            .output()
            .unwrap();
        assert!(out.status.success());
        let probe: Value = serde_json::from_slice(&out.stdout).unwrap();
        let stream = &probe["streams"][0];
        assert_eq!(stream["codec_name"], "gif");
        assert_eq!(stream["width"], 160);
        assert_eq!(stream["height"], 90);
        assert_eq!(stream["duration"], "1.000000");
        let packets = probe["packets"].as_array().unwrap();
        assert_eq!(packets.len(), 23);
        for (packet, frame) in packets.iter().zip((0..25).filter(|n| ![3, 10].contains(n))) {
            assert_eq!(packet["pts_time"], format!("{:.6}", frame as f64 / 25.0));
        }
        let mut running = command(&ffmpeg)
            .args(["-nostdin", "-v", "error", "-re", "-i"])
            .arg(&source)
            .args(["-vf", "palettegen=stats_mode=diff", "-f", "null", "-"])
            .spawn()
            .unwrap();
        request.cancel.store(true, Ordering::Release);
        assert_eq!(request.wait(&mut running), Err("Cancelado.".into()));
        assert!(!running.try_wait().unwrap().unwrap().success());
        assert!(matches!(request.save_gif(bin, &source), Err(e) if e == "Cancelado."));
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 2);
    }
    #[test]
    fn remux_tags_and_lossless_packets() {
        let dir = tempfile::tempdir().unwrap();
        let ffmpeg = media_tool("ffmpeg");
        let ffprobe = media_tool("ffprobe");
        let bin = ffmpeg.parent().unwrap();
        let source = dir.path().join("sample.mp4");
        assert!(
            Command::new(&ffmpeg)
                .args([
                    "-v",
                    "error",
                    "-f",
                    "lavfi",
                    "-i",
                    "color=blue:size=640x360:rate=5",
                    "-f",
                    "lavfi",
                    "-i",
                    "sine=frequency=300",
                    "-t",
                    "1",
                    "-c:v",
                    "libx264",
                    "-c:a",
                    "aac",
                    "-metadata",
                    "title=Sample",
                    "-metadata",
                    "artist=Brisa"
                ])
                .arg(&source)
                .status()
                .unwrap()
                .success()
        );
        let packets = |path: &Path| {
            let output = Command::new(&ffprobe)
                .args([
                    "-v",
                    "error",
                    "-show_packets",
                    "-show_data_hash",
                    "sha256",
                    "-show_entries",
                    "packet=data_hash",
                    "-of",
                    "json",
                ])
                .arg(path)
                .output()
                .unwrap();
            assert!(output.status.success());
            let probe: Value = serde_json::from_slice(&output.stdout).unwrap();
            let mut hashes: Vec<_> = probe["packets"]
                .as_array()
                .unwrap()
                .iter()
                .map(|packet| {
                    let hash = packet["data_hash"].as_str().unwrap();
                    assert!(hash.starts_with("SHA256:") && hash.len() == 71);
                    hash.to_owned()
                })
                .collect();
            hashes.sort();
            assert!(hashes.len() > 40);
            hashes
        };
        let mut r = Request {
            url: String::new(),
            preview: false,
            audio: false,
            cancel: Default::default(),
            prefs: Settings {
                folder: dir.path().into(),
                ..Default::default()
            },
            selection: Some(Selection {
                selector: "sample".into(),
                width: 640,
                height: 360,
                codec: 1,
                audio: true,
                gif: false,
                photo: false,
            }),
        };
        for (strip, container, ext) in [(false, 1, "mp4"), (true, 1, "mp4"), (true, 2, "mkv")] {
            r.prefs.strip = strip;
            r.prefs.container = container;
            let Event::Saved(path) = r.finish(bin, &source).unwrap() else {
                panic!()
            };
            assert_eq!(path.extension().unwrap(), ext);
            assert_eq!(packets(&source), packets(&path));
            let tags = Command::new(&ffprobe)
                .args(["-v", "error", "-show_entries", "format_tags=title,artist"])
                .arg(path)
                .output()
                .unwrap();
            assert_eq!(
                String::from_utf8_lossy(&tags.stdout).contains("Sample"),
                !strip
            );
        }
        r.selection.as_mut().unwrap().width = 1280;
        assert!(r.finish(bin, &source).is_err());
    }
    #[test]
    fn links() {
        for u in [
            "youtube.com/watch?v=abcdefghijk&list=abc",
            "youtu.be/abcdefghijk",
            "x.com/user/status/12",
            "instagram.com/reel/123",
            "facebook.com/watch/?v=12",
            "www.tiktok.com/@a/video/123",
            "soundcloud.com/artist/song",
        ] {
            assert_eq!(
                validate(&format!("https://{u}")),
                Ok(u.starts_with("soundcloud")),
                "{u}"
            );
        }
        for u in [
            "file:///tmp/a",
            "https://youtube.com.evil.org/watch?v=1",
            "https://youtube.com/playlist?list=123",
            "https://soundcloud.com/artist/sets/list",
            "https://x.com/u/status/1 https://x.com/u/status/2",
            "https://u:p@instagram.com/p/abc",
        ] {
            assert!(validate(u).is_err())
        }
    }
    #[test]
    fn wav_audio_converts_to_pcm_without_lossy_encoding() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("tone.m4a");
        let ffmpeg = media_tool("ffmpeg");
        let bin = ffmpeg.parent().unwrap();
        assert!(
            Command::new(&ffmpeg)
                .args([
                    "-v",
                    "error",
                    "-f",
                    "lavfi",
                    "-i",
                    "sine=frequency=440:duration=0.2",
                    "-c:a",
                    "aac"
                ])
                .arg(&source)
                .status()
                .unwrap()
                .success()
        );
        let prefs = Settings {
            folder: dir.path().into(),
            audio: 3,
            ..Default::default()
        };
        let request = Request {
            url: String::new(),
            preview: false,
            audio: true,
            cancel: Default::default(),
            selection: Some(Selection {
                selector: "0".into(),
                width: 0,
                height: 0,
                codec: 0,
                audio: true,
                gif: false,
                photo: false,
            }),
            prefs,
        };
        let Event::Saved(path) = request.finish(bin, &source).unwrap() else {
            panic!()
        };
        assert_eq!(path.extension().unwrap(), "wav");
        let probe = Command::new(media_tool("ffprobe"))
            .args([
                "-v",
                "error",
                "-select_streams",
                "a:0",
                "-show_entries",
                "stream=codec_name:format=format_name",
                "-of",
                "default=nw=1",
            ])
            .arg(&path)
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&probe.stdout);
        assert!(text.contains("codec_name=pcm_s16le"), "{text}");
        assert!(text.contains("format_name=wav"), "{text}");
    }

    #[test]
    fn collision() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("clip.mp4");
        fs::write(&p, b"original").unwrap();
        let sub = tempfile::tempdir_in(dir.path()).unwrap();
        let f = sub.path().join("clip.mp4");
        fs::write(&f, b"new").unwrap();
        let out = publish(&f, dir.path(), &AtomicBool::new(false)).unwrap();
        assert_eq!(fs::read(p).unwrap(), b"original");
        assert_eq!(fs::read(out).unwrap(), b"new");
    }
    #[test]
    fn cancellation_prevents_publication() {
        let dir = tempfile::tempdir().unwrap();
        let work = tempfile::tempdir_in(dir.path()).unwrap();
        let path = work.path().join("clip.mp4");
        fs::write(&path, b"new").unwrap();
        assert_eq!(
            publish(&path, dir.path(), &AtomicBool::new(true)).unwrap_err(),
            "Cancelado."
        );
        assert!(!dir.path().join("clip.mp4").exists());
    }
    #[test]
    fn missing_format_retry_excludes_access_errors() {
        let unavailable = "ERROR: Requested format is not available.";
        assert_eq!(reason(unavailable), MISSING_FORMAT);
        assert_ne!(
            reason(&format!("HTTP Error 403\n{unavailable}")),
            MISSING_FORMAT
        );
        assert_ne!(reason("private video, formats unavailable"), MISSING_FORMAT);
    }
    #[test]
    fn pyinstaller_warning_does_not_turn_errors_into_boot_failures() {
        let warning = "[PYI-12936:WARNING] Failed to remove temporary directory: C:\\Temp\\_MEI1\nERROR: Video unavailable\n";
        assert!(!boot_failure(warning, Some(1)));
        assert!(boot_failure(
            "[PYI-1:ERROR] Failed to extract yt-dlp.exe",
            Some(1)
        ));
        assert!(boot_failure("", None));
        assert!(boot_failure("yt-dlp: error: no such option: --x", Some(2)));
    }
    #[test]
    #[cfg(feature = "qa")]
    #[ignore = "requires network access to install components"]
    fn packaged_engine_downloads_local_hls() {
        use std::io::{Read, Write};
        use std::net::TcpListener;
        let (_guard, tools) = match crate::releases::active() {
            Ok(found) => found,
            Err(_) => {
                crate::releases::tools(true).unwrap();
                crate::releases::active().unwrap()
            }
        };
        let ffmpeg = crate::releases::tool(&tools, "ffmpeg").unwrap();
        let dir = tempfile::tempdir().unwrap();
        let media = dir.path().join("media");
        fs::create_dir_all(&media).unwrap();
        let status = Command::new(&ffmpeg)
            .current_dir(&media)
            .args([
                "-hide_banner",
                "-loglevel",
                "error",
                "-y",
                "-f",
                "lavfi",
                "-i",
                "testsrc2=size=160x90:rate=25:d=2",
                "-f",
                "lavfi",
                "-i",
                "sine=frequency=440:duration=2",
                "-c:v",
                "libx264",
                "-preset",
                "ultrafast",
                "-c:a",
                "aac",
                "-f",
                "hls",
                "-hls_time",
                "1",
                "-hls_playlist_type",
                "vod",
                "-hls_segment_filename",
                "seg-%d.ts",
                "index.m3u8",
            ])
            .status()
            .unwrap();
        assert!(status.success());
        fs::copy(media.join("index.m3u8"), media.join("job-1.m3u8")).unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        unsafe { std::env::set_var("BRISA_QA_HTTP_PORT", port.to_string()) };
        let root = media.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { continue };
                let mut buffer = [0u8; 2048];
                let count = stream.read(&mut buffer).unwrap_or(0);
                let request = String::from_utf8_lossy(&buffer[..count]);
                let path = request
                    .split_whitespace()
                    .nth(1)
                    .unwrap_or("/")
                    .trim_start_matches('/');
                let body = fs::read(root.join(path)).unwrap_or_default();
                let head = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(head.as_bytes());
                let _ = stream.write_all(&body);
            }
        });
        let (tx, _rx) = async_channel::unbounded();
        let prefs = Settings {
            folder: dir.path().to_path_buf(),
            ..Default::default()
        };
        let cancel = Arc::new(AtomicBool::new(false));
        let url = "https://youtu.be/brisa-fixture-1".to_owned();
        let request = Request {
            url: url.clone(),
            prefs: prefs.clone(),
            preview: true,
            audio: false,
            selection: None,
            cancel: cancel.clone(),
        };
        let event = request
            .run(tx.clone(), None)
            .unwrap_or_else(|error| panic!("preview failed: {error}"));
        let Event::Preview(items) = event else {
            panic!("unexpected preview event");
        };
        let selection = items[0].catalog.video(&prefs, 0).unwrap();
        let request = Request {
            url,
            prefs,
            preview: false,
            audio: false,
            selection: Some(selection),
            cancel,
        };
        let event = request
            .run(tx, items[0].source.as_deref())
            .unwrap_or_else(|error| panic!("download failed: {error}"));
        match event {
            Event::Saved(path) => assert!(path.is_file() && fs::metadata(path).unwrap().len() > 0),
            _ => panic!("unexpected download event"),
        }
    }
    #[test]
    fn structured_progress_is_bounded_and_formatted() {
        let progress = parse_progress(
            r#"{"downloaded_bytes":1048576,"total_bytes_estimate":4194304,"speed":524288,"eta":65}"#,
        )
        .unwrap();
        assert_eq!(progress.percent, 25);
        assert_eq!(progress.speed, "512.0 KiB/s");
        assert_eq!(progress.eta, "1:05");
        assert_eq!(progress.size, "4.0 MiB");
        assert!(parse_progress(r#"{"downloaded_bytes":5,"total_bytes":0}"#).is_none());
        assert!(parse_progress("not json").is_none());
    }

    #[test]
    fn native_transfer_arguments() {
        let request = Request {
            url: String::new(),
            prefs: Settings::default(),
            cancel: Default::default(),
            audio: false,
            preview: false,
            selection: Some(Selection {
                selector: "v+a".into(),
                width: 1920,
                height: 1080,
                codec: 1,
                audio: true,
                gif: false,
                photo: false,
            }),
        };
        let mut c = Command::new("yt-dlp");
        request.args(&mut c).unwrap();
        let args: Vec<_> = c.get_args().map(|s| s.to_str().unwrap()).collect();
        assert!(args.windows(2).any(|p| p == ["--fragment-retries", "8"]));
        assert!(
            args.windows(2)
                .any(|p| p == ["--merge-output-format", "mp4/mkv"])
        );
        assert!(args.windows(2).any(|p| p == ["--http-chunk-size", "16M"]));
        assert!(!args.contains(&"--downloader"));
        let pos = args
            .iter()
            .position(|a| *a == "--concurrent-fragments")
            .unwrap();
        assert!((1..=16).contains(&args[pos + 1].parse::<usize>().unwrap()));
    }
}
pub struct Request {
    pub url: String,
    pub prefs: Settings,
    pub preview: bool,
    pub audio: bool,
    pub selection: Option<Selection>,
    pub cancel: Arc<AtomicBool>,
}

pub struct Session {
    _guard: crate::components::Guard,
    tools: PathBuf,
    executable: PathBuf,
}

impl Session {
    pub fn open() -> Result<Self, String> {
        let (_guard, tools) = match crate::releases::active() {
            Ok(found) => found,
            Err(_) => {
                crate::releases::tools(true)?;
                crate::releases::active()?
            }
        };
        let executable = crate::releases::tool(&tools, "yt-dlp")?;
        Ok(Self {
            _guard,
            tools,
            executable,
        })
    }
}

fn publish_subtitles(path: &Path, dir: &Path, cancel: &AtomicBool) {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return;
    };
    let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
        return;
    };
    let prefix = format!("{stem}.");
    if let Some(parent) = path.parent()
        && let Ok(entries) = std::fs::read_dir(parent)
    {
        for entry in entries.flatten() {
            let file_name = entry.file_name();
            let Some(file_name) = file_name.to_str() else {
                continue;
            };
            if file_name == name || !file_name.starts_with(&prefix) {
                continue;
            }
            let ext = entry
                .path()
                .extension()
                .and_then(|e| e.to_str())
                .map(str::to_ascii_lowercase);
            if matches!(ext.as_deref(), Some("srt" | "vtt" | "ass")) {
                let _ = publish(&entry.path(), dir, cancel);
            }
        }
    }
}

fn publish(file: &Path, dir: &Path, cancel: &AtomicBool) -> Result<PathBuf, String> {
    if !file
        .symlink_metadata()
        .is_ok_and(|meta| meta.is_file() && meta.len() > 0)
    {
        return Err("Archivo no válido.".into());
    }
    let stem = file
        .file_stem()
        .and_then(|s| s.to_str())
        .ok_or("Nombre no válido.")?;
    let ext = file
        .extension()
        .and_then(|s| s.to_str())
        .ok_or("Formato desconocido.")?;
    for i in 0..10000 {
        if cancel.load(Ordering::Acquire) {
            return Err("Cancelado.".into());
        }
        let name = if i == 0 {
            format!("{stem}.{ext}")
        } else {
            format!("{stem} ({i}).{ext}")
        };
        let dest = dir.join(name);
        match fs::hard_link(file, &dest) {
            Ok(()) => return Ok(dest),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(_) => {
                let mut out = match fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(&dest)
                {
                    Ok(f) => f,
                    Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                    Err(_) => return Err("No se puede guardar aquí. Cambia de carpeta.".into()),
                };
                let copy = fs::File::open(file).and_then(|mut f| {
                    let mut buf = vec![0; 256 * 1024];
                    while !cancel.load(Ordering::Acquire) {
                        let n = f.read(&mut buf)?;
                        if n == 0 {
                            return Ok(());
                        }
                        out.write_all(&buf[..n])?;
                    }
                    Err(std::io::ErrorKind::Interrupted.into())
                });
                if copy.is_err() {
                    drop(out);
                    let _ = fs::remove_file(&dest);
                    if cancel.load(Ordering::Acquire) {
                        return Err("Cancelado.".into());
                    }
                    return Err("No se pudo copiar. Comprueba el espacio libre.".into());
                }
                return Ok(dest);
            }
        }
    }
    Err("Demasiados archivos con ese nombre.".into())
}
const MISSING_FORMAT: &str = "No hay un formato disponible para esta selección.";

fn boot_failure(errors: &str, code: Option<i32>) -> bool {
    code.is_none()
        || errors.contains("dyld[")
        || errors.contains("no such option:")
        || errors
            .lines()
            .any(|line| line.contains("[PYI-") && line.contains(":ERROR]"))
}

fn reason(log: &str) -> String {
    let s = log.to_lowercase();
    if s.contains("private") || s.contains("login") || s.contains("sign in") || s.contains("log in")
    {
        "El servicio exige iniciar sesión o verificar el acceso."
    } else if s.contains("http error 403") || s.contains("http error 429") {
        "El servicio bloqueó la solicitud. Inténtalo más tarde."
    } else if s.contains("timed out") || s.contains("resolve") || s.contains("network") {
        "No hay conexión con el servicio. Revisa la red."
    } else if s.contains("no space") {
        "No queda espacio libre."
    } else if s.contains("requested format is not available") {
        MISSING_FORMAT
    } else {
        "No se pudo obtener el contenido. Comprueba que sea público."
    }
    .into()
}
impl Request {
    fn args(&self, c: &mut Command) -> Result<(), String> {
        if self.preview {
            c.args(["--skip-download", "--dump-single-json"]);
        } else {
            let fragments = Download::fragments(self.audio).to_string();
            c.args([
                "--concurrent-fragments",
                &fragments,
                "--http-chunk-size",
                "16M",
                "--fragment-retries",
                "8",
                "--file-access-retries",
                "3",
                "--retry-sleep",
                "fragment:exp=1:8",
                "--retry-sleep",
                "http:exp=1:8",
            ]);
            if self.prefs.aria2
                && let Some(aria) = find_on_path("aria2c")
            {
                c.arg("--downloader")
                    .arg(format!("http,https:{}", aria.display()))
                    .arg("--downloader-args")
                    .arg(format!("aria2c:--no-conf=true -x {fragments} -s {fragments} -k 2M --max-tries=4 --retry-wait=2"));
            }
            if self.prefs.subtitles {
                c.args([
                    "--write-subs",
                    "--write-auto-subs",
                    "--sub-langs",
                    "en,es,en.*,es.*",
                    "--convert-subs",
                    "srt",
                ]);
            }
            c.args([
                "--no-simulate",
                "--newline",
                "--progress",
                "--progress-delta",
                "0.25",
                "--progress-template",
                "download:P%(progress)j",
                "--print",
                "post_process:PFinalizando…",
                "--print",
                "after_move:F%(filepath)j",
                "-o",
                "%(title).120B [%(id).36B].%(ext)s",
            ]);
            let track = self
                .selection
                .as_ref()
                .ok_or("Sin pista compatible. Cambia los ajustes.")?;
            c.args([
                "-f",
                &track.selector,
                "--merge-output-format",
                track.merge_format(self.prefs.container),
                "--abort-on-unavailable-fragments",
            ]);
        }
        Ok(())
    }
    fn wait(&self, child: &mut std::process::Child) -> Result<bool, String> {
        let started = std::time::Instant::now();
        loop {
            if self.cancel.load(Ordering::Acquire) {
                terminate(child);
                return Err("Cancelado.".into());
            }
            match child.try_wait() {
                Ok(Some(status)) => return Ok(status.success()),
                Ok(None) => {}
                Err(_) => {
                    terminate(child);
                    return Err("No se pudo comprobar la descarga.".into());
                }
            }
            if self.preview && started.elapsed() >= Duration::from_secs(90) {
                terminate(child);
                return Err("La lectura del enlace agotó el tiempo de espera.".into());
            }
            thread::sleep(Duration::from_millis(60));
        }
    }
    fn probe(&self, bin: &Path, path: &Path) -> Result<Value, String> {
        if self.cancel.load(Ordering::Acquire) {
            return Err("Cancelado.".into());
        }
        let mut probe = command(&crate::releases::tool(bin, "ffprobe")?)
            .args([
                "-v",
                "error",
                "-show_entries",
                "stream=codec_type,codec_name,codec_tag_string,width,height:format=format_name",
                "-of",
                "json",
            ])
            .arg(path)
            .stdout(Stdio::piped())
            .stdin(Stdio::null())
            .spawn()
            .map_err(|_| "No se pudo comprobar el archivo.")?;
        let mut stdout = probe.stdout.take().unwrap();
        let reader = thread::spawn(move || {
            let mut bytes = Vec::new();
            stdout.read_to_end(&mut bytes).map(|_| bytes)
        });
        let status = self.wait(&mut probe);
        let bytes = reader
            .join()
            .ok()
            .and_then(Result::ok)
            .ok_or("Archivo no válido.")?;
        if !status? {
            return Err("Archivo no válido.".into());
        }
        serde_json::from_slice(&bytes).map_err(|_| "Archivo no válido.".into())
    }

    #[cfg(test)]
    fn finish(&self, bin: &Path, path: &Path) -> Result<Event, String> {
        self.finish_reporting(bin, path, |_| {})
    }

    fn finish_reporting(
        &self,
        bin: &Path,
        path: &Path,
        report: impl Fn(&str),
    ) -> Result<Event, String> {
        report("Verificando archivo…");
        let meta = self.probe(bin, path)?;
        let streams = meta["streams"].as_array().ok_or("Archivo sin pistas.")?;
        let p = &self.prefs;
        let sound = if p.mute {
            None
        } else {
            streams
                .iter()
                .find(|s| s["codec_type"] == "audio")
                .and_then(|s| s["codec_name"].as_str())
        };
        let track = self.selection.as_ref().ok_or("Sin pista compatible.")?;
        if track.audio && sound.is_none() {
            return Err("La pista de audio no está disponible.".into());
        }
        if track.photo {
            if p.subtitles {
                publish_subtitles(path, &p.folder, &self.cancel);
            }
            return publish(path, &p.folder, &self.cancel).map(Event::Saved);
        }
        let mut cmd = command(&crate::releases::tool(bin, "ffmpeg")?);
        cmd.args(["-nostdin", "-v", "error", "-n", "-i"]).arg(path);
        let ext = if self.audio {
            cmd.args(["-map", "0:a:0"]);
            if p.audio == 0 {
                cmd.args(["-c:a", "copy"]);
                match sound.unwrap_or("") {
                    "aac" | "alac" => "m4a",
                    "opus" => "opus",
                    "vorbis" => "ogg",
                    "mp3" => "mp3",
                    "flac" => "flac",
                    codec if codec.starts_with("pcm_") => "wav",
                    _ => "mka",
                }
            } else if p.audio == 3 {
                if sound.is_some_and(|codec| codec.starts_with("pcm_")) {
                    cmd.args(["-c:a", "copy"]);
                } else {
                    let lossless = matches!(sound, Some("flac" | "alac" | "wavpack" | "ape"));
                    cmd.args(["-c:a", if lossless { "pcm_s24le" } else { "pcm_s16le" }]);
                }
                "wav"
            } else {
                let (codec, ext) = match p.audio {
                    1 => ("libmp3lame", "mp3"),
                    2 => ("aac", "m4a"),
                    4 => ("libopus", "opus"),
                    5 => ("libvorbis", "ogg"),
                    _ => ("aac", "m4a"),
                };
                cmd.args(["-c:a", codec, "-b:a", &format!("{}k", RATES[p.bitrate])]);
                ext
            }
        } else {
            let video = streams
                .iter()
                .find(|s| s["codec_type"] == "video")
                .ok_or("Falta la pista de vídeo.")?;
            track.verify(video)?;
            if track.gif {
                report("Convirtiendo a GIF…");
                return self.save_gif_reporting(bin, path, report);
            }
            let mp4 = matches!(video["codec_name"].as_str(), Some("h264" | "hevc" | "av1"))
                && matches!(sound, None | Some("aac" | "alac"));
            let webm = matches!(video["codec_name"].as_str(), Some("vp9" | "av1"))
                && matches!(sound, None | Some("opus" | "vorbis"));
            if p.container == 1 && !mp4 {
                return Err("Pistas incompatibles con MP4. Usa Auto, MKV o WebM.".into());
            }
            if p.container == 3 && !webm {
                return Err("Pistas incompatibles con WebM. Usa Auto, MP4 o MKV.".into());
            }
            cmd.args(["-map", "0:v:0"]);
            if !p.mute {
                cmd.args(["-map", "0:a:0?"]);
            }
            cmd.args(["-c", "copy"]);
            if p.container == 3 {
                "webm"
            } else if mp4 && p.container != 2 {
                if video["codec_name"] == "hevc" {
                    cmd.args(["-tag:v", "hvc1"]);
                }
                "mp4"
            } else {
                "mkv"
            }
        };
        let container = meta["format"]["format_name"].as_str().unwrap_or_default();
        let compatible = match ext {
            "mp4" | "m4a" => container.split(',').any(|s| s == "mp4"),
            "mkv" | "mka" => container.split(',').any(|s| s == "matroska"),
            "opus" | "ogg" => container.split(',').any(|s| s == "ogg"),
            "webm" => container.split(',').any(|s| s == "webm" || s == "matroska"),
            _ => container == ext,
        };
        if !p.strip
            && (!self.audio || matches!(p.audio, 0 | 3))
            && compatible
            && path.extension().is_some_and(|e| e == ext)
            && streams.len() == usize::from(!self.audio) + usize::from(sound.is_some())
            && !streams.iter().any(|s| {
                ext == "mp4" && s["codec_name"] == "hevc" && s["codec_tag_string"] != "hvc1"
            })
        {
            if p.subtitles {
                publish_subtitles(path, &p.folder, &self.cancel);
            }
            return publish(path, &p.folder, &self.cancel).map(Event::Saved);
        }
        if p.strip {
            cmd.args([
                "-map_metadata",
                "-1",
                "-map_metadata:s",
                "-1",
                "-map_chapters",
                "-1",
                "-fflags",
                "+bitexact",
            ]);
        }
        let staging =
            tempfile::tempdir_in(path.parent().unwrap()).map_err(|_| "No queda espacio libre.")?;
        let output = staging
            .path()
            .join(path.file_name().unwrap())
            .with_extension(ext);
        let mut child = cmd
            .args(["-threads", "2"])
            .arg(&output)
            .spawn()
            .map_err(|_| "No se pudo iniciar FFmpeg.")?;
        if !self.wait(&mut child)? {
            return Err("No se pudo guardar. Comprueba formato y espacio.".into());
        }
        report("Verificando archivo…");
        let result = self.probe(bin, &output)?;
        let checked = result["streams"].as_array().ok_or("Archivo sin pistas.")?;
        if checked.len() != usize::from(!self.audio) + usize::from(sound.is_some())
            || (sound.is_some() && !checked.iter().any(|s| s["codec_type"] == "audio"))
        {
            return Err("Archivo no válido.".into());
        }
        if !self.audio {
            track.verify(
                checked
                    .iter()
                    .find(|s| s["codec_type"] == "video")
                    .ok_or("Falta la pista de vídeo.")?,
            )?;
        }
        if p.subtitles {
            publish_subtitles(&output, &p.folder, &self.cancel);
        }
        publish(&output, &p.folder, &self.cancel).map(Event::Saved)
    }
    pub fn run(&self, tx: Sender<Event>, source: Option<&Value>) -> Result<Event, String> {
        if self.cancel.load(Ordering::Acquire) {
            return Err("Cancelado.".into());
        }
        self.run_in(&Session::open()?, tx, source)
    }

    pub fn run_in(
        &self,
        session: &Session,
        tx: Sender<Event>,
        source: Option<&Value>,
    ) -> Result<Event, String> {
        let mut result = self.run_with(&session.tools, &session.executable, tx.clone(), source);
        if !self.preview && result.as_ref().err().map(String::as_str) == Some(MISSING_FORMAT) {
            let _ = tx.try_send(Event::Progress("Reintentando la descarga…".into()));
            for _ in 0..10 {
                if self.cancel.load(Ordering::Acquire) {
                    return Err("Cancelado.".into());
                }
                thread::sleep(Duration::from_millis(100));
            }
            let fallback = crate::twitter::normalize(&self.url)
                .is_some()
                .then_some(source)
                .flatten();
            result = self.run_with(&session.tools, &session.executable, tx, fallback);
        }
        result
    }
    fn reference(&self, exe: &Path, id: &str) -> Option<Value> {
        let mut child = command(exe)
            .args([
                "--ignore-config",
                "--no-plugin-dirs",
                "--no-cache-dir",
                "--use-extractors",
                "twitter",
                "--socket-timeout",
                "5",
                "--extractor-retries",
                "0",
                "--skip-download",
                "--dump-pages",
                "--no-quiet",
                "--playlist-end",
                "1",
                "--",
            ])
            .arg(format!("https://x.com/i/status/{id}"))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        let pipe = child.stdout.take()?;
        let reader = thread::spawn(move || {
            let mut post = None;
            for line in BufReader::new(pipe).lines().map_while(Result::ok) {
                if post.is_none() {
                    post = post_response(&line);
                }
            }
            post
        });
        let status = self.wait(&mut child);
        let post = reader.join().ok()?;
        status.ok()?;
        post
    }
    fn spotify(&self, bin: &Path, tx: Sender<Event>) -> Result<Event, String> {
        let collection = crate::spotify::resolve(&self.url)?;
        if self.preview {
            let preview = collection
                .tracks
                .iter()
                .find_map(|track| track.preview.clone())
                .ok_or("Spotify no ofrece vista previa para esta pista.")?;
            let seconds = collection
                .tracks
                .first()
                .map(|track| track.duration_ms / 1000)
                .unwrap_or(0);
            let meta = serde_json::json!({
                "title": collection.label(),
                "uploader": "Vista previa oficial",
                "extractor_key": "Spotify",
                "duration_string": format!("{}:{:02}", seconds / 60, seconds % 60),
                "thumbnail": collection.cover,
                "formats": [{
                    "format_id": "spotify-preview",
                    "ext": "mp3",
                    "vcodec": "none",
                    "acodec": "mp3",
                    "abr": 96,
                    "filesize": 600000,
                    "url": preview
                }]
            });
            return previews(vec![meta], false);
        }
        let wav = self.prefs.audio == 3;
        let paths = crate::spotify::download_collection(
            &self.url,
            bin,
            &self.prefs.folder,
            wav,
            &self.cancel,
            &|message| {
                let _ = tx.try_send(Event::Progress(message.into()));
            },
        )?;
        paths
            .last()
            .cloned()
            .map(Event::Saved)
            .ok_or_else(|| "No se pudo descargar la vista previa de Spotify.".into())
    }
    fn run_with(
        &self,
        bin: &Path,
        exe: &Path,
        tx: Sender<Event>,
        source: Option<&Value>,
    ) -> Result<Event, String> {
        if self.cancel.load(Ordering::Acquire) {
            return Err("Cancelado.".into());
        }
        if crate::spotify::parse(&self.url).is_some() {
            return self.spotify(bin, tx);
        }
        let tmp = if self.preview {
            tempfile::tempdir()
        } else {
            tempfile::Builder::new()
                .prefix(".brisa-")
                .tempdir_in(&self.prefs.folder)
        }
        .map_err(|_| "No se puede escribir aquí. Cambia de carpeta.")?;
        let log = tmp.path().join("errors.log");
        let twitter = crate::twitter::normalize(&self.url);
        #[cfg(feature = "qa")]
        let fixture = crate::qa::fixture_url(&self.url);
        #[cfg(not(feature = "qa"))]
        let fixture: Option<String> = None;
        #[cfg(feature = "qa")]
        let fixture_exe = fixture
            .as_ref()
            .and_then(|_| std::env::var_os("BRISA_QA_YTDLP").map(PathBuf::from));
        #[cfg(feature = "qa")]
        let exe = fixture_exe.as_deref().unwrap_or(exe);
        let mut c = command(exe);
        if let Some(dir) = bin.parent() {
            let mut dirs = vec![dir.to_path_buf()];
            if let Some(path) = std::env::var_os("PATH") {
                dirs.extend(std::env::split_paths(&path));
            }
            if let Ok(path) = std::env::join_paths(dirs) {
                c.env("PATH", path);
            }
        }
        c.env("PYTHONUTF8", "1").env("PYTHONIOENCODING", "utf-8");
        c.current_dir(tmp.path())
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(fs::File::create(&log).map_err(|_| "No se pudo crear el registro temporal.")?)
            .args([
                "--ignore-config",
                "--no-plugin-dirs",
                "--no-playlist",
                "--playlist-end",
                if twitter.is_some() { "4" } else { "1" },
                "--no-overwrites",
                "--no-colors",
                "--no-cache-dir",
                "--socket-timeout",
                "15",
                "--retries",
                "6",
                "--extractor-retries",
                "3",
                "--ffmpeg-location",
            ])
            .arg(bin)
            .arg("--js-runtimes")
            .arg(format!(
                "deno:{}",
                crate::releases::tool(bin, "deno")?.display()
            ));
        c.args([
            "--use-extractors",
            if fixture.is_some() {
                "generic"
            } else if twitter.is_some() {
                "twitter.*"
            } else {
                "youtube.*,twitter.*,instagram.*,facebook.*,tiktok.*,vm.tiktok,soundcloud.*"
            },
            // yt-dlp defaults to tv/visionos and adds web_embedded when YouTube asks for login.
            "--extractor-args",
            "youtube:player_client=default,web_embedded",
        ]);
        let download = (!self.preview).then(Download::start);
        self.args(&mut c)?;
        if self.preview && twitter.is_some() {
            c.args(["--dump-pages", "--no-quiet"]);
        }
        if let Some(meta) = source {
            let path = tmp.path().join("media.info.json");
            fs::File::create(&path)
                .and_then(|file| serde_json::to_writer(file, meta).map_err(std::io::Error::other))
                .map_err(|_| "No se pudo crear el registro temporal.")?;
            c.arg("--load-info-json").arg(path);
        } else {
            c.arg("--")
                .arg(fixture.as_ref().or(twitter.as_ref()).unwrap_or(&self.url));
        }
        let mut child = c.spawn().map_err(|_| BOOT_ERROR)?;
        let progress = tx.clone();
        let stdout = child.stdout.take().unwrap();
        let reader = thread::spawn(move || {
            let mut result = String::new();
            let mut post = None;
            let mut reader = BufReader::new(stdout);
            let mut buffer = Vec::new();
            loop {
                buffer.clear();
                match reader.read_until(b'\n', &mut buffer) {
                    Ok(0) => break,
                    Ok(_) => {}
                    Err(error) => {
                        eprintln!("Brisa yt-dlp stdout: {error}");
                        break;
                    }
                }
                let line = String::from_utf8_lossy(&buffer);
                let line = line.trim_end_matches(['\r', '\n']);
                if line.starts_with("ey") && post.is_none() {
                    post = post_response(line);
                } else if let Some(p) = line.strip_prefix('P') {
                    if p.starts_with('{') {
                        if let Some(progress) = parse_progress(p) {
                            let _ = tx.try_send(Event::Stats(progress));
                        }
                    } else {
                        let _ = tx.try_send(Event::Progress(p.trim().to_owned()));
                    }
                } else if line.starts_with('{') || line.starts_with('F') {
                    result = line.to_owned();
                }
            }
            (result, post)
        });
        let status = self.wait(&mut child);
        drop(download);
        let (line, mut post) = reader.join().map_err(|_| "No se pudo leer la respuesta.")?;
        let success = status?;
        if self.preview && twitter.is_some() {
            if post.is_some() {
                match crate::twitter::resolve_with(&self.url, &self.cancel, |id| {
                    post.take().or_else(|| self.reference(exe, id))
                }) {
                    Ok(items) => return previews(items, true),
                    Err(e) if e == "Vista previa no disponible." => {}
                    Err(e) => return Err(e),
                }
            }
            if !success {
                match crate::twitter::resolve(&self.url, &self.cancel) {
                    Ok(items) => return previews(items, true),
                    Err(e) if e == "Vista previa no disponible." => {}
                    Err(e) => return Err(e),
                }
            }
        }
        if !success {
            let errors = fs::read_to_string(log).unwrap_or_default();
            eprintln!("Brisa yt-dlp: {}", errors.trim());
            let code = child.try_wait().ok().flatten().and_then(|s| s.code());
            if boot_failure(&errors, code) {
                return Err(BOOT_ERROR.into());
            }
            return Err(reason(&errors));
        }
        if self.preview {
            let mut meta: Value =
                serde_json::from_str(&line).map_err(|_| "Vista previa no disponible.")?;
            if twitter.is_some()
                && let Some(entries) = meta.get_mut("entries").and_then(Value::as_array_mut)
            {
                return previews(std::mem::take(entries), true);
            }
            previews(vec![meta], twitter.is_some())
        } else {
            let path: PathBuf = serde_json::from_str(line.strip_prefix('F').unwrap_or(""))
                .map_err(|_| "No se encontró el archivo descargado.")?;
            let path = tmp.path().join(path);
            if path.parent().and_then(|p| p.canonicalize().ok()) != tmp.path().canonicalize().ok()
                || !path.symlink_metadata().is_ok_and(|meta| meta.is_file())
            {
                return Err("No se encontró el archivo final.".into());
            }
            self.finish_reporting(bin, &path, |stage| {
                let _ = progress.try_send(Event::Progress(stage.into()));
            })
        }
    }
}
const BOOT_ERROR: &str = "No se pudo iniciar yt-dlp.";
