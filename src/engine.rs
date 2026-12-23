use crate::{
    formats::{Catalog, Selection},
    settings::{RATES, Settings},
};
use async_channel::Sender;
use serde_json::Value;
use std::{
    fs,
    io::{BufRead, BufReader},
    os::unix::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};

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
    } else if domain("youtube.com") {
        (parts[0] == "watch" && has("v"))
            || matches!(parts.as_slice(), ["shorts" | "live" | "embed", _])
    } else if host == "youtu.be" {
        parts.len() == 1 && !parts[0].is_empty()
    } else if domain("x.com") || domain("twitter.com") {
        matches!(
            parts.as_slice(),
            [_, "status", _, ..] | ["i", "web", "status", _, ..]
        )
    } else if domain("instagram.com") {
        matches!(
            parts.as_slice(),
            ["p" | "reel" | "reels" | "tv", _] | [_, "p" | "reel", _]
        )
    } else if domain("facebook.com") {
        matches!(
            parts.as_slice(),
            ["reel", _] | ["share", "v" | "r", _] | [_, "videos", _, ..]
        ) || matches!(parts[0], "watch" | "video.php") && has("v")
    } else if host == "fb.watch" {
        !parts[0].is_empty()
    } else if domain("tiktok.com") {
        matches!(parts.as_slice(), [_, "video", _] | ["t", _])
            || matches!(host, "vm.tiktok.com" | "vt.tiktok.com") && !parts[0].is_empty()
    } else {
        false
    };
    if valid { Ok(sound) } else { Err(invalid) }
}

pub enum Event {
    Progress(String),
    Preview(String, String, Catalog),
    Saved(PathBuf),
    Error(String),
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn resolution_limits() {
        let bin = Path::new(env!("CARGO_MANIFEST_DIR")).join("bin/yt-dlp");
        let fixture = tempfile::NamedTempFile::new().unwrap();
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
            fs::write(fixture.path(),serde_json::json!({
                "id":"fixture","title":"test","extractor":"test","webpage_url":"https://example.invalid/",
                "formats":formats
            }).to_string()).unwrap();
            let catalog = Catalog::parse(
                &serde_json::from_slice(&fs::read(fixture.path()).unwrap()).unwrap(),
            );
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
                    .arg(fixture.path())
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
    fn remux_tags_and_lossless_packets() {
        let dir = tempfile::tempdir().unwrap();
        let bin = Path::new(env!("CARGO_MANIFEST_DIR")).join("bin");
        let source = dir.path().join("sample.mp4");
        assert!(
            Command::new(bin.join("ffmpeg"))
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
            let output = Command::new(bin.join("ffprobe"))
                .args([
                    "-v",
                    "error",
                    "-show_packets",
                    "-show_data_hash",
                    "sha256",
                    "-show_entries",
                    "packet=data_hash",
                    "-of",
                    "csv=p=0",
                ])
                .arg(path)
                .output()
                .unwrap();
            assert!(output.status.success());
            let mut hashes: Vec<_> = String::from_utf8(output.stdout)
                .unwrap()
                .lines()
                .filter(|s| s.starts_with("SHA256:"))
                .map(str::to_string)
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
            }),
        };
        for (strip, container, ext) in [(false, 1, "mp4"), (true, 1, "mp4"), (true, 2, "mkv")] {
            r.prefs.strip = strip;
            r.prefs.container = container;
            let Event::Saved(path) = r.finish(&bin, &source).unwrap() else {
                panic!()
            };
            assert_eq!(path.extension().unwrap(), ext);
            assert_eq!(packets(&source), packets(&path));
            let tags = Command::new(bin.join("ffprobe"))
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
        assert!(r.finish(&bin, &source).is_err());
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
    fn collision() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("clip.mp4");
        fs::write(&p, b"original").unwrap();
        let sub = tempfile::tempdir_in(dir.path()).unwrap();
        let f = sub.path().join("clip.mp4");
        fs::write(&f, b"new").unwrap();
        let out = publish(&f, dir.path()).unwrap();
        assert_eq!(fs::read(p).unwrap(), b"original");
        assert_eq!(fs::read(out).unwrap(), b"new");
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
fn publish(file: &Path, dir: &Path) -> Result<PathBuf, String> {
    let stem = file
        .file_stem()
        .and_then(|s| s.to_str())
        .ok_or("Nombre no válido.")?;
    let ext = file
        .extension()
        .and_then(|s| s.to_str())
        .ok_or("Formato desconocido.")?;
    for i in 0..10000 {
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
                if fs::File::open(file)
                    .and_then(|mut f| std::io::copy(&mut f, &mut out))
                    .is_err()
                {
                    let _ = fs::remove_file(&dest);
                    return Err("No se pudo copiar. Comprueba el espacio libre.".into());
                }
                return Ok(dest);
            }
        }
    }
    Err("Demasiados archivos con ese nombre.".into())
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
    } else if s.contains("format") {
        "No hay un formato disponible para esta selección."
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
            c.args([
                "--no-simulate",
                "--newline",
                "--progress",
                "--progress-delta",
                "0.25",
                "--progress-template",
                "download:P%(info.ext)s · %(progress._percent_str)s · %(progress._speed_str)s",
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
                "mkv",
                "--abort-on-unavailable-fragments",
            ]);
        }
        Ok(())
    }
    fn wait(&self, child: &mut std::process::Child) -> Result<bool, String> {
        loop {
            if self.cancel.load(Ordering::Acquire) {
                unsafe {
                    libc::kill(-(child.id() as i32), libc::SIGKILL);
                }
                let _ = child.wait();
                return Err("Cancelado.".into());
            }
            if let Some(status) = child
                .try_wait()
                .map_err(|_| "No se pudo comprobar la descarga.")?
            {
                return Ok(status.success());
            }
            thread::sleep(Duration::from_millis(60));
        }
    }
    fn finish(&self, bin: &Path, path: &Path) -> Result<Event, String> {
        let result = Command::new(bin.join("ffprobe"))
            .args([
                "-v",
                "error",
                "-show_entries",
                "stream=codec_type,codec_name,width,height",
                "-of",
                "json",
            ])
            .arg(path)
            .output()
            .map_err(|_| "No se pudo comprobar el archivo.")?;
        let meta: Value =
            serde_json::from_slice(&result.stdout).map_err(|_| "Archivo no válido.")?;
        let streams = meta["streams"].as_array().ok_or("Archivo sin pistas.")?;
        let sound = streams
            .iter()
            .find(|s| s["codec_type"] == "audio")
            .and_then(|s| s["codec_name"].as_str());
        let track = self.selection.as_ref().ok_or("Sin pista compatible.")?;
        if track.audio && sound.is_none() {
            return Err("La pista de audio no está disponible.".into());
        }
        let p = &self.prefs;
        let mut cmd = Command::new(bin.join("ffmpeg"));
        cmd.process_group(0)
            .args(["-nostdin", "-v", "error", "-n", "-i"])
            .arg(path);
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
                    _ => "mka",
                }
            } else {
                cmd.args([
                    "-c:a",
                    if p.audio == 1 { "libmp3lame" } else { "aac" },
                    "-b:a",
                    &format!("{}k", RATES[p.bitrate]),
                ]);
                if p.audio == 1 { "mp3" } else { "m4a" }
            }
        } else {
            let video = streams
                .iter()
                .find(|s| s["codec_type"] == "video")
                .ok_or("Falta la pista de vídeo.")?;
            track.verify(video)?;
            let mp4 = matches!(video["codec_name"].as_str(), Some("h264" | "hevc" | "av1"))
                && matches!(sound, None | Some("aac" | "alac"));
            if p.container == 1 && !mp4 {
                return Err("Pistas incompatibles con MP4. Usa Auto o MKV.".into());
            }
            cmd.args(["-map", "0:v:0", "-map", "0:a:0?", "-c", "copy"]);
            if mp4 && p.container != 2 {
                if video["codec_name"] == "hevc" {
                    cmd.args(["-tag:v", "hvc1"]);
                }
                "mp4"
            } else {
                "mkv"
            }
        };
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
            .arg(&output)
            .spawn()
            .map_err(|_| "No se pudo iniciar FFmpeg.")?;
        if !self.wait(&mut child)? {
            return Err("No se pudo guardar. Comprueba formato y espacio.".into());
        }
        publish(&output, &p.folder).map(Event::Saved)
    }
    pub fn run(&self, bin: &Path, tx: Sender<Event>) -> Result<Event, String> {
        if let Some(engine) = crate::updater::selected(bin) {
            let result = self.run_with(bin, &engine.path(), tx.clone());
            if self.cancel.load(Ordering::Acquire)
                || result.as_ref().err().map(String::as_str) != Some(BOOT_ERROR)
            {
                return result;
            }
            engine.rollback();
            let _ = tx.send_blocking(Event::Progress("Volviendo al motor incluido…".into()));
        }
        self.run_with(bin, &bin.join("yt-dlp"), tx)
    }
    fn run_with(&self, bin: &Path, exe: &Path, tx: Sender<Event>) -> Result<Event, String> {
        if self.cancel.load(Ordering::Acquire) {
            return Err("Cancelado.".into());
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
        let mut c = Command::new(exe);
        c.current_dir(tmp.path())
            .process_group(0)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(fs::File::create(&log).map_err(|_| "No se pudo crear el registro temporal.")?)
            .args([
                "--ignore-config",
                "--no-plugin-dirs",
                "--no-playlist",
                "--playlist-end",
                "1",
                "--no-overwrites",
                "--no-colors",
                "--no-cache-dir",
                "--socket-timeout",
                "15",
                "--retries",
                "2",
                "--ffmpeg-location",
            ])
            .arg(bin)
            .arg("--js-runtimes")
            .arg(format!("deno:{}", bin.join("deno").display()));
        c.args([
            "--use-extractors",
            "youtube.*,twitter.*,instagram.*,facebook.*,tiktok.*,vm.tiktok,soundcloud.*",
        ]);
        self.args(&mut c)?;
        let mut child = c.arg("--").arg(&self.url).spawn().map_err(|_| BOOT_ERROR)?;
        let stdout = child.stdout.take().unwrap();
        let reader = thread::spawn(move || {
            let mut result = String::new();
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if let Some(p) = line.strip_prefix('P') {
                    let _ = tx.send_blocking(Event::Progress(
                        p.trim().replace("Unknown B/s", "calculando…"),
                    ));
                } else if line.starts_with('{') || line.starts_with('F') {
                    result = line;
                }
            }
            result
        });
        let status = self.wait(&mut child);
        let line = reader.join().map_err(|_| "No se pudo leer la respuesta.")?;
        if !status? {
            let errors = fs::read_to_string(log).unwrap_or_default();
            if child
                .try_wait()
                .ok()
                .flatten()
                .is_some_and(|s| s.code().is_none())
                || errors.contains("[PYI-")
                || errors.contains("dyld[")
                || errors.contains("no such option:")
            {
                return Err(BOOT_ERROR.into());
            }
            return Err(reason(&errors));
        }
        if self.preview {
            let meta: Value =
                serde_json::from_str(&line).map_err(|_| "Vista previa no disponible.")?;
            if meta.get("entries").is_some() || meta["is_live"] == true || meta["has_drm"] == true {
                return Err(
                    "Usa un solo vídeo o pista pública sin DRM, no una lista ni un directo.".into(),
                );
            }
            let text = |key: &str| meta[key].as_str().unwrap_or("");
            let info = [
                text("extractor_key"),
                text("uploader"),
                text("duration_string"),
            ]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join("  ·  ");
            let catalog = Catalog::parse(&meta);
            if !catalog.has_video() && catalog.audio(&self.prefs).is_none() {
                return Err("No hay pistas disponibles.".into());
            }
            Ok(Event::Preview(text("title").into(), info, catalog))
        } else {
            let path: PathBuf = serde_json::from_str(line.strip_prefix('F').unwrap_or(""))
                .map_err(|_| "No se encontró el archivo descargado.")?;
            let path = tmp.path().join(path);
            if path.parent().and_then(|p| p.canonicalize().ok()) != tmp.path().canonicalize().ok()
                || !path.is_file()
            {
                return Err("No se encontró el archivo final.".into());
            }
            self.finish(bin, &path)
        }
    }
}
const BOOT_ERROR: &str = "No se pudo iniciar yt-dlp.";
