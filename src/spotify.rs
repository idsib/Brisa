use serde_json::Value;
use std::{
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
    sync::{
        LazyLock, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

const EMBED: &str = "https://open.spotify.com/embed";
const MAX_HTML: u64 = 3 << 20;
const MAX_AUDIO: u64 = 12 << 20;
const MAX_COVER: u64 = 4 << 20;
const MAX_TRACKS: usize = 100;
const CACHE_TTL: Duration = Duration::from_secs(600);

#[derive(Clone, Debug)]
pub struct Track {
    pub id: String,
    pub title: String,
    pub artists: String,
    pub duration_ms: u64,
    pub preview: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Collection {
    pub kind: String,
    pub name: String,
    pub subtitle: String,
    pub cover: Option<String>,
    pub tracks: Vec<Track>,
}

impl Collection {
    pub fn label(&self) -> String {
        match self.kind.as_str() {
            "track" => self.name.clone(),
            "album" => {
                if self.subtitle.is_empty() {
                    self.name.clone()
                } else {
                    format!("{} — {}", self.name, self.subtitle)
                }
            }
            _ => self.name.clone(),
        }
    }
    pub fn info(&self) -> String {
        let count = self.tracks.len();
        let label = if count == 1 {
            "1 pista".to_owned()
        } else {
            format!("{count} pistas")
        };
        format!("Spotify  ·  {label}  ·  vista previa oficial")
    }
}

pub fn parse(input: &str) -> Option<(String, String)> {
    let url = url::Url::parse(input).ok()?;
    if url.scheme() != "https"
        || url.port().is_some()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return None;
    }
    let host = url.host_str()?;
    if host != "open.spotify.com" && host != "play.spotify.com" {
        return None;
    }
    let parts: Vec<_> = url
        .path()
        .trim_matches('/')
        .split('/')
        .filter(|part| !part.is_empty())
        .collect();
    let index = parts
        .iter()
        .position(|part| matches!(*part, "track" | "album" | "playlist"))?;
    let kind = parts[index].to_owned();
    let id = parts.get(index + 1)?;
    if id.len() < 8
        || id.len() > 64
        || !id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
    {
        return None;
    }
    Some((kind, (*id).to_owned()))
}

fn http() -> Option<&'static reqwest::blocking::Client> {
    static CLIENT: LazyLock<Option<reqwest::blocking::Client>> = LazyLock::new(|| {
        reqwest::blocking::Client::builder()
            .https_only(true)
            .redirect(reqwest::redirect::Policy::limited(3))
            .connect_timeout(Duration::from_secs(8))
            .timeout(Duration::from_secs(20))
            .user_agent(concat!("Brisa/", env!("CARGO_PKG_VERSION")))
            .build()
            .ok()
    });
    CLIENT.as_ref()
}

fn text(value: &Value, key: &str) -> String {
    value[key]
        .as_str()
        .unwrap_or("")
        .replace('\u{a0}', " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn artist_names(value: &Value) -> String {
    value["artists"]
        .as_array()
        .map(|list| {
            list.iter()
                .filter_map(|a| a["name"].as_str())
                .collect::<Vec<_>>()
                .join(", ")
        })
        .unwrap_or_default()
}

fn cover(value: &Value) -> Option<String> {
    if let Some(sources) = value["coverArt"]["sources"].as_array()
        && let Some(url) = sources
            .iter()
            .filter_map(|s| s["url"].as_str())
            .max_by_key(|url| url.len())
    {
        return Some(url.to_owned());
    }
    value["visualIdentity"]["image"]
        .as_array()
        .and_then(|images| {
            images
                .iter()
                .filter_map(|i| {
                    let url = i["url"].as_str()?;
                    let size =
                        i["maxWidth"].as_u64().unwrap_or(0) + i["maxHeight"].as_u64().unwrap_or(0);
                    Some((size, url))
                })
                .max_by_key(|(size, _)| *size)
                .map(|(_, url)| url.to_owned())
        })
}

fn preview(value: &Value) -> Option<String> {
    let url = value["audioPreview"]["url"].as_str()?;
    let parsed = url::Url::parse(url).ok()?;
    let host = parsed.host_str()?;
    (parsed.scheme() == "https"
        && parsed.port().is_none()
        && (host.ends_with(".scdn.co") || host.ends_with(".spotifycdn.com")))
    .then(|| url.to_owned())
}

fn track_id(value: &Value) -> Option<String> {
    value["uri"]
        .as_str()
        .and_then(|uri| uri.strip_prefix("spotify:track:"))
        .map(str::to_owned)
        .or_else(|| value["id"].as_str().map(str::to_owned))
}

fn embedded_json(html: &str) -> Option<Value> {
    let marker = "__NEXT_DATA__";
    let script = html.find(marker)?;
    let open = html[script..].find('>')? + script + 1;
    let close = html[open..].find("</script>")? + open;
    serde_json::from_str(&html[open..close]).ok()
}

fn parse_collection(kind: &str, id: &str, data: &Value) -> Result<Collection, String> {
    let entity = &data["props"]["pageProps"]["state"]["data"]["entity"];
    if !entity.is_object() {
        return Err("No se pudo leer la información de Spotify.".into());
    }
    let name = {
        let name = text(entity, "name");
        if name.is_empty() {
            text(entity, "title")
        } else {
            name
        }
    };
    if name.is_empty() {
        return Err("No se pudo leer la información de Spotify.".into());
    }
    let image = cover(entity);
    if kind == "track" {
        let artists = artist_names(entity);
        let title = text(entity, "title");
        let preview = preview(entity);
        return Ok(Collection {
            kind: "track".into(),
            name: if title.is_empty() {
                name.clone()
            } else {
                title
            },
            subtitle: artists.clone(),
            cover: image,
            tracks: vec![Track {
                id: track_id(entity).unwrap_or_else(|| id.to_owned()),
                title: {
                    let title = text(entity, "title");
                    if title.is_empty() { name } else { title }
                },
                artists,
                duration_ms: entity["duration"].as_u64().unwrap_or(0),
                preview,
            }],
        });
    }
    let mut tracks = Vec::new();
    if let Some(list) = entity["trackList"].as_array() {
        for item in list.iter().take(MAX_TRACKS) {
            let title = text(item, "title");
            if title.is_empty() {
                continue;
            }
            let Some(id) = track_id(item) else { continue };
            tracks.push(Track {
                id,
                title,
                artists: text(item, "subtitle"),
                duration_ms: item["duration"].as_u64().unwrap_or(0),
                preview: preview(item),
            });
        }
    }
    if tracks.is_empty() {
        return Err("No se encontraron pistas en Spotify.".into());
    }
    Ok(Collection {
        kind: kind.to_owned(),
        name,
        subtitle: text(entity, "subtitle"),
        cover: image,
        tracks,
    })
}

static CACHE: LazyLock<Mutex<Vec<(Instant, String, Collection)>>> =
    LazyLock::new(|| Mutex::new(Vec::new()));

fn cached(kind: &str, id: &str) -> Option<Collection> {
    let key = format!("{kind}:{id}");
    let mut cache = CACHE.lock().ok()?;
    cache.retain(|(at, _, _)| at.elapsed() < CACHE_TTL);
    cache
        .iter()
        .find(|(_, k, _)| k == &key)
        .map(|(_, _, collection)| collection.clone())
}

fn store(kind: &str, id: &str, collection: &Collection) {
    if let Ok(mut cache) = CACHE.lock() {
        cache.push((Instant::now(), format!("{kind}:{id}"), collection.clone()));
        cache.truncate(32);
    }
}

pub fn resolve(input: &str) -> Result<Collection, String> {
    let (kind, id) = parse(input).ok_or("Enlace de Spotify no válido.")?;
    if let Some(collection) = cached(&kind, &id) {
        return Ok(collection);
    }
    let client = http().ok_or("No se pudo conectar con Spotify.")?;
    let response = client
        .get(format!("{EMBED}/{kind}/{id}"))
        .send()
        .and_then(|r| r.error_for_status())
        .map_err(|_| "No se pudo leer la información de Spotify.".to_string())?;
    let mut html = String::new();
    response
        .take(MAX_HTML + 1)
        .read_to_string(&mut html)
        .map_err(|_| "No se pudo leer la información de Spotify.".to_string())?;
    if html.len() as u64 > MAX_HTML {
        return Err("No se pudo leer la información de Spotify.".into());
    }
    let data = embedded_json(&html).ok_or("No se pudo leer la información de Spotify.")?;
    let collection = parse_collection(&kind, &id, &data)?;
    store(&kind, &id, &collection);
    Ok(collection)
}

fn trusted_cdn(url: &str) -> bool {
    url::Url::parse(url).ok().is_some_and(|u| {
        u.scheme() == "https"
            && u.port().is_none()
            && u.host_str()
                .is_some_and(|h| h.ends_with(".scdn.co") || h.ends_with(".spotifycdn.com"))
    })
}

fn download_bytes(url: &str, path: &Path, max: u64) -> Result<(), String> {
    if !trusted_cdn(url) {
        return Err("Fuente de audio de Spotify no válida.".into());
    }
    let client = http().ok_or("No se pudo conectar con Spotify.")?;
    let response = client
        .get(url)
        .send()
        .and_then(|r| r.error_for_status())
        .map_err(|_| "No se pudo descargar la vista previa de Spotify.".to_string())?;
    let mut file = fs::File::create(path)
        .map_err(|_| "No se puede escribir aquí. Cambia de carpeta.".to_string())?;
    let copied = io::copy(&mut response.take(max + 1), &mut file)
        .map_err(|_| "No se pudo descargar la vista previa de Spotify.".to_string())?;
    if copied > max || copied == 0 {
        return Err("No se pudo descargar la vista previa de Spotify.".into());
    }
    file.sync_all().ok();
    Ok(())
}

fn sanitize(value: &str, limit: usize) -> String {
    let cleaned: String = value
        .chars()
        .map(|c| {
            if c.is_control() || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
                ' '
            } else {
                c
            }
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    cleaned
        .chars()
        .take(limit)
        .collect::<String>()
        .trim()
        .to_owned()
}

fn unique_output(dir: &Path, stem: &str, ext: &str) -> PathBuf {
    for i in 0..10_000 {
        let name = if i == 0 {
            format!("{stem}.{ext}")
        } else {
            format!("{stem} ({i}).{ext}")
        };
        let path = dir.join(name);
        if !path.exists() {
            return path;
        }
    }
    dir.join(format!("{stem} (overflow).{ext}"))
}

pub fn atomic_save(source: &Path, path: &Path) -> Result<(), String> {
    match fs::hard_link(source, path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
            Err("No se puede guardar aquí. Cambia de carpeta.".into())
        }
        Err(_) => fs::copy(source, path)
            .map(|_| ())
            .map_err(|_| "No se puede guardar aquí. Cambia de carpeta.".into()),
    }
}

fn wait_child(child: &mut std::process::Child, cancel: &AtomicBool) -> bool {
    loop {
        if cancel.load(Ordering::Acquire) {
            let _ = child.kill();
            let _ = child.wait();
            return false;
        }
        match child.try_wait() {
            Ok(Some(status)) => return status.success(),
            Ok(None) => std::thread::sleep(Duration::from_millis(40)),
            Err(_) => return false,
        }
    }
}

pub fn download_collection(
    input: &str,
    tools: &Path,
    dir: &Path,
    wav: bool,
    cancel: &AtomicBool,
    report: &(dyn Fn(&str) + Send + Sync),
) -> Result<Vec<PathBuf>, String> {
    use crate::engine::command;
    let collection = resolve(input)?;
    let ffmpeg = crate::releases::tool(tools, "ffmpeg")?;
    let staging = tempfile::Builder::new()
        .prefix(".brisa-spotify-")
        .tempdir_in(dir)
        .map_err(|_| "No se puede escribir aquí. Cambia de carpeta.".to_string())?;
    let total = collection.tracks.len();
    let mut saved = Vec::new();
    let mut last_error = String::new();
    let mut audio_index = 0usize;
    for (index, track) in collection.tracks.iter().enumerate() {
        if cancel.load(Ordering::Acquire) {
            return Err("Cancelado.".into());
        }
        let Some(preview) = track.preview.as_deref() else {
            last_error = "Spotify no ofrece vista previa para esta pista.".into();
            continue;
        };
        let progress = (index * 100 / total.max(1)).to_string();
        report(&format!(
            "Descargando Spotify… {progress}% ({}/{total})",
            index + 1
        ));
        let audio = staging.path().join(format!("{index}.audio"));
        if let Err(error) = download_bytes(preview, &audio, MAX_AUDIO) {
            last_error = error;
            continue;
        }
        let mut cover_path: Option<PathBuf> = None;
        if !wav && let Some(cover_url) = collection.cover.as_deref() {
            let candidate = staging.path().join(format!("{index}.cover"));
            if download_bytes(cover_url, &candidate, MAX_COVER).is_ok()
                && fs::metadata(&candidate)
                    .map(|m| m.len() > 0)
                    .unwrap_or(false)
            {
                cover_path = Some(candidate);
            }
        }
        let ext = if wav { "wav" } else { "mp3" };
        let mut stem = sanitize(&track.title, 100);
        if !track.artists.is_empty() {
            stem = format!("{} - {}", stem, sanitize(&track.artists, 60));
        }
        let album = sanitize(&collection.name, 80);
        if collection.kind != "track" {
            let prefix = format!("{:02} ", index + 1);
            stem = format!("{prefix}{stem}");
        }
        if stem.trim().is_empty() {
            stem = format!("Spotify {}", track.id);
        }
        let output = staging.path().join(format!("{index}.{ext}"));
        let mut cmd = command(&ffmpeg);
        cmd.args(["-nostdin", "-v", "error", "-y", "-i"])
            .arg(&audio);
        if let Some(cover) = &cover_path {
            cmd.arg("-i").arg(cover);
        }
        cmd.arg("-map").arg("0:a:0");
        if cover_path.is_some() {
            cmd.args(["-map", "1:v:0"]);
        }
        if wav {
            cmd.args(["-c:a", "pcm_s16le"]);
        } else {
            cmd.args(["-c:a", "copy"]);
        }
        if cover_path.is_some() {
            cmd.args([
                "-c:v",
                "mjpeg",
                "-disposition:v",
                "attached_pic",
                "-id3v2_version",
                "3",
            ]);
        }
        let track_number = if collection.kind == "track" {
            1
        } else {
            index + 1
        };
        for (key, value) in [
            ("title", track.title.as_str()),
            ("artist", track.artists.as_str()),
            ("album", album.as_str()),
            ("track", &format!("{track_number}/{total}")),
        ] {
            if !value.is_empty() {
                cmd.arg("-metadata").arg(format!("{key}={value}"));
            }
        }
        cmd.arg(&output)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());
        let mut child = cmd
            .spawn()
            .map_err(|_| "No se pudo iniciar FFmpeg.".to_string())?;
        if !wait_child(&mut child, cancel) {
            last_error = "No se pudo guardar el archivo. Comprueba formato y espacio.".into();
            continue;
        }
        if fs::metadata(&output).map(|m| m.len() > 0).unwrap_or(false) {
            let destination = unique_output(dir, &stem, ext);
            if let Err(error) = atomic_save(&output, &destination) {
                last_error = error;
                continue;
            }
            saved.push(destination);
            audio_index += 1;
        }
    }
    if saved.is_empty() {
        return Err(if last_error.is_empty() {
            "No se pudo descargar la vista previa de Spotify.".into()
        } else {
            last_error
        });
    }
    report(&format!(
        "Descargando Spotify… 100% ({audio_index}/{total})"
    ));
    Ok(saved)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_track_album_and_playlist_links() {
        assert_eq!(
            parse("https://open.spotify.com/track/4cOdK2wGLETKBW3PvgPWqT?si=x"),
            Some(("track".into(), "4cOdK2wGLETKBW3PvgPWqT".into()))
        );
        assert_eq!(
            parse("https://open.spotify.com/intl-es/album/6eUW0wxWtzkFdaEFsTJto6"),
            Some(("album".into(), "6eUW0wxWtzkFdaEFsTJto6".into()))
        );
        assert_eq!(
            parse("https://open.spotify.com/playlist/37i9dQZF1DXcBWIGoYBM5M"),
            Some(("playlist".into(), "37i9dQZF1DXcBWIGoYBM5M".into()))
        );
        assert!(parse("https://open.spotify.com/user/abc").is_none());
        assert!(parse("https://open.spotify.com.evil.org/track/4cOdK2wGLETKBW3PvgPWqT").is_none());
        assert!(parse("http://open.spotify.com/track/4cOdK2wGLETKBW3PvgPWqT").is_none());
    }

    #[test]
    fn parses_embedded_metadata_and_keeps_playlist_order() {
        let json: Value = serde_json::json!({
            "props": {"pageProps": {"state": {"data": {"entity": {
                "type": "playlist", "name": "Mix", "subtitle": "Spotify",
                "coverArt": {"sources": [{"url": "https://i.scdn.co/image/abc"}]},
                "trackList": [
                    {"uri": "spotify:track:1111111111", "title": "First", "subtitle": "A",
                     "duration": 1000, "audioPreview": {"url": "https://p.scdn.co/mp3-preview/1"}},
                    {"uri": "spotify:track:2222222222", "title": "Second", "subtitle": "B",
                     "duration": 2000, "audioPreview": {"url": "https://p.scdn.co/mp3-preview/2"}}
                ]
            }}}}}
        });
        let c = parse_collection("playlist", "x", &json).unwrap();
        assert_eq!(c.name, "Mix");
        assert_eq!(c.tracks.len(), 2);
        assert_eq!(c.tracks[0].title, "First");
        assert_eq!(c.tracks[1].artists, "B");
        assert_eq!(c.cover.as_deref(), Some("https://i.scdn.co/image/abc"));
    }

    #[test]
    #[ignore = "uses network and the installed media tools"]
    fn native_spotify_downloads_official_preview() {
        let dir = tempfile::tempdir().unwrap();
        let (_, tools) = crate::releases::active().unwrap();
        let collection = resolve("https://open.spotify.com/track/4cOdK2wGLETKBW3PvgPWqT").unwrap();
        assert_eq!(collection.tracks.len(), 1);
        assert!(collection.tracks[0].preview.is_some());
        let paths = download_collection(
            "https://open.spotify.com/track/4cOdK2wGLETKBW3PvgPWqT",
            &tools,
            dir.path(),
            false,
            &AtomicBool::new(false),
            &|_| {},
        )
        .unwrap();
        assert_eq!(paths.len(), 1);
        assert!(dir.path().join(paths[0].file_name().unwrap()).is_file());
    }

    #[test]
    fn rejects_untrusted_preview_and_cover_hosts() {
        assert!(trusted_cdn("https://p.scdn.co/mp3-preview/a"));
        assert!(!trusted_cdn("https://evil.org/a.mp3"));
        assert!(!trusted_cdn("http://p.scdn.co/a"));
    }
}
