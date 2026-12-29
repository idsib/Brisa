use crate::settings::{CODECS, RES, Settings};
use serde_json::Value;

#[derive(Clone, Debug)]
struct Track {
    id: String,
    ext: String,
    video_codec: String,
    bytes: Option<f64>,
    bitrate: Option<f64>,
    width: u64,
    height: u64,
    codec: usize,
    sound: String,
    rate: u64,
    video: bool,
    audio: bool,
    image: bool,
    preference: i64,
    fps: f64,
}
fn codec(name: &str) -> usize {
    if name.starts_with("avc") || name == "h264" {
        1
    } else if name.starts_with("hev") || name.starts_with("hvc") || name == "h265" {
        2
    } else if name.starts_with("vp9") || name.starts_with("vp09") {
        3
    } else if name.starts_with("av01") || name == "av1" {
        4
    } else {
        0
    }
}
fn aac(name: &str) -> bool {
    name == "aac" || name.starts_with("mp4a")
}
impl Track {
    fn parse(f: &Value, duration: Option<f64>) -> Option<Self> {
        let id = f["format_id"].as_str()?;
        if id.is_empty()
            || !id
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"-_.".contains(&c))
            || !f["has_drm"].is_null() && f["has_drm"] != false
            || f["ext"] == "mhtml"
        {
            return None;
        }
        let number = |k: &str| f[k].as_f64().unwrap_or_default() as u64;
        let v = f["vcodec"].as_str().unwrap_or("");
        let sound = f["acodec"].as_str().unwrap_or("");
        let image = matches!(
            f["ext"].as_str(),
            Some("jpg" | "jpeg" | "png" | "webp" | "avif")
        );
        let video = !image
            && v != "none"
            && !matches!(f["ext"].as_str(), Some("m4a" | "mp3" | "opus" | "ogg"));
        let audio = sound != "none";
        if !video && !audio && !image {
            return None;
        }
        let positive = |key: &str| f[key].as_f64().filter(|n| *n > 0.0);
        let bitrate = positive("tbr").or_else(|| {
            let v = if video { positive("vbr")? } else { 0.0 };
            let a = if audio { positive("abr")? } else { 0.0 };
            Some(v + a)
        });
        let bytes = positive("filesize")
            .or_else(|| positive("filesize_approx"))
            .or_else(|| Some(positive("duration").or(duration)? * bitrate? * 125.0));
        Some(Self {
            id: id.into(),
            ext: f["ext"].as_str().unwrap_or_default().to_ascii_uppercase(),
            video_codec: v.into(),
            bytes,
            bitrate,
            width: number("width"),
            height: number("height"),
            codec: codec(v),
            sound: sound.into(),
            rate: number("tbr").max(number(if video { "vbr" } else { "abr" })),
            video,
            audio,
            image,
            preference: f["language_preference"].as_i64().unwrap_or(-1),
            fps: positive("fps").unwrap_or_default(),
        })
    }
    fn resolution(&self) -> u64 {
        self.width.min(self.height)
    }
}

#[derive(Clone, Default, Debug)]
pub struct Catalog {
    tracks: Vec<Track>,
    gif: bool,
}
#[derive(Clone, Debug)]
pub struct Selection {
    pub selector: String,
    pub width: u64,
    pub height: u64,
    pub codec: usize,
    pub audio: bool,
    pub gif: bool,
    pub photo: bool,
}
impl Selection {
    pub fn merge_format(&self, container: usize) -> &'static str {
        match container {
            1 => "mp4",
            3 => "webm",
            0 if matches!(self.codec, 1 | 2 | 4) => "mp4/mkv",
            _ => "mkv",
        }
    }

    pub fn detail(&self) -> String {
        let mut parts = Vec::new();
        if self.width.min(self.height) > 0 {
            parts.push(format!("{} × {}", self.width, self.height))
        }
        if self.photo {
            parts.push("Foto".into())
        } else if self.gif {
            parts.push("GIF".into())
        } else if self.codec != 0 {
            parts.push(CODECS[self.codec].to_owned())
        }
        if !self.audio {
            parts.push("Sin audio".into())
        }
        parts.join("  ·  ")
    }
    pub fn verify(&self, v: &Value) -> Result<(), String> {
        if self.width.min(self.height) > 0
            && (v["width"] != self.width || v["height"] != self.height)
            || self.codec != 0 && codec(v["codec_name"].as_str().unwrap_or("")) != self.codec
        {
            return Err("La pista cambió. Vuelve a pegar el enlace.".into());
        }
        Ok(())
    }
}
impl Catalog {
    pub fn parse(meta: &Value) -> Self {
        let gif = (meta["extractor"] == "twitter" || meta["extractor_key"] == "Twitter")
            && crate::twitter::is_gif(meta);
        let duration = meta["duration"].as_f64().filter(|n| *n > 0.0);
        Self {
            gif,
            tracks: meta["formats"]
                .as_array()
                .map(|v| v.as_slice())
                .unwrap_or_else(|| std::slice::from_ref(meta))
                .iter()
                .filter_map(|f| Track::parse(f, duration))
                .collect(),
        }
    }
    pub fn is_gif(&self) -> bool {
        self.gif
    }
    pub fn details(&self, selection: &Selection) -> String {
        if self.gif {
            return "GIF · ∞".into();
        }
        let Some(tracks) = selection
            .selector
            .split('+')
            .map(|id| self.tracks.iter().find(|t| t.id == id))
            .collect::<Option<Vec<_>>>()
        else {
            return String::new();
        };
        let mut parts = Vec::new();
        let mut formats = Vec::new();
        for t in &tracks {
            if !t.ext.is_empty() && !formats.contains(&t.ext.as_str()) {
                formats.push(t.ext.as_str());
            }
        }
        if !formats.is_empty() {
            parts.push(formats.join(" + "));
        }
        for t in &tracks {
            if t.video && !t.video_codec.is_empty() {
                parts.push(if t.codec == 0 {
                    t.video_codec.clone()
                } else {
                    CODECS[t.codec].to_owned()
                });
            }
            if t.audio && !t.sound.is_empty() {
                parts.push(if aac(&t.sound) {
                    "AAC".into()
                } else {
                    t.sound.to_ascii_uppercase()
                });
            }
        }
        if let Some(t) = tracks.iter().find(|t| t.video && t.fps > 0.0) {
            parts.push(format!("{} FPS", t.fps));
        }
        if let Some(rate) = tracks.iter().map(|t| t.bitrate).sum::<Option<f64>>() {
            parts.push(format!("{rate:.0} kb/s"));
        }
        if let Some(bytes) = tracks.iter().map(|t| t.bytes).sum::<Option<f64>>() {
            parts.push(format!("≈{:.1} MiB", bytes / 1_048_576.0));
        }
        parts.join(" · ")
    }
    pub fn has_video(&self) -> bool {
        self.tracks.iter().any(|t| t.video)
    }
    fn sound(&self, economy: bool, mp4: bool, webm: bool, standalone: bool) -> Option<&Track> {
        self.tracks
            .iter()
            .filter(|t| {
                t.audio
                    && (!standalone || !t.video)
                    && (!mp4 || aac(&t.sound) || t.sound.is_empty())
                    && (!webm || matches!(t.sound.as_str(), "opus" | "vorbis"))
            })
            .max_by_key(|t| {
                (
                    !t.video,
                    t.rate != 0,
                    t.preference,
                    if economy { u64::MAX - t.rate } else { t.rate },
                )
            })
    }
    pub fn audio(&self, p: &Settings) -> Option<Selection> {
        if self.gif {
            return None;
        }
        let t = self.sound(p.economy, false, false, false)?;
        Some(Selection {
            selector: t.id.clone(),
            width: 0,
            height: 0,
            codec: 0,
            audio: true,
            gif: false,
            photo: false,
        })
    }
    pub fn video(&self, p: &Settings, index: usize) -> Option<Selection> {
        let target = RES[index];
        let mp4 = !self.gif && p.container == 1;
        let webm = !self.gif && p.container == 3;
        let separate = if self.gif || p.mute {
            None
        } else {
            self.sound(false, mp4, webm, true)
        };
        let has_sound = !p.mute && !self.gif && self.tracks.iter().any(|t| t.audio);
        let t = self
            .tracks
            .iter()
            .filter(|t| {
                t.video
                    && (target == 0 || t.resolution() == target)
                    && (!mp4 || t.codec != 3 && (!t.audio || t.sound.is_empty() || aac(&t.sound)))
                    && (!webm
                        || matches!(t.codec, 3 | 4)
                            && (!t.audio
                                || t.sound.is_empty()
                                || matches!(t.sound.as_str(), "opus" | "vorbis")))
                    && (p.mute || t.audio || separate.is_some() || !has_sound)
            })
            .max_by_key(|t| {
                (
                    p.mute && !t.audio,
                    t.resolution(),
                    t.width.saturating_mul(t.height),
                    p.codec != 0 && t.codec == p.codec,
                    t.rate != 0,
                    if p.compact { 0 } else { t.fps as u64 },
                    if p.compact { u64::MAX - t.rate } else { t.rate },
                )
            })?;
        let mut selector = t.id.clone();
        if !p.mute
            && !t.audio
            && let Some(a) = separate
        {
            selector.push('+');
            selector.push_str(&a.id)
        }
        Some(Selection {
            selector,
            width: t.width,
            height: t.height,
            codec: t.codec,
            audio: !self.gif && !p.mute && (t.audio || separate.is_some()),
            gif: self.gif,
            photo: false,
        })
    }
    pub fn has_photo(&self) -> bool {
        self.tracks.iter().any(|t| t.image)
    }
    pub fn photo(&self) -> Option<Selection> {
        let t = self.tracks.iter().filter(|t| t.image).max_by_key(|t| {
            (
                t.width.saturating_mul(t.height),
                t.bytes.unwrap_or(0.) as u64,
            )
        })?;
        Some(Selection {
            selector: t.id.clone(),
            width: t.width,
            height: t.height,
            codec: 0,
            audio: false,
            gif: false,
            photo: true,
        })
    }
    pub fn choices(&self, p: &Settings) -> Vec<usize> {
        (0..RES.len())
            .filter(|i| self.video(p, *i).is_some())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn details_include_separate_audio() {
        let c = Catalog::parse(&json!({"duration": 8, "formats": [
            {"format_id":"v","ext":"mp4","vcodec":"avc1","acodec":"none","fps":29.97,
             "filesize":10485760,"filesize_approx":5242880,"tbr":2000},
            {"format_id":"a","ext":"m4a","vcodec":"none","acodec":"mp4a.40.2","abr":128}
        ]}));
        let s = c.video(&Settings::default(), 0).unwrap();
        assert_eq!(
            c.clone().details(&s),
            "MP4 + M4A · H.264 · AAC · 29.97 FPS · 2128 kb/s · ≈10.1 MiB"
        );
        let a = c.audio(&Settings::default()).unwrap();
        assert_eq!(c.details(&a), "M4A · AAC · 128 kb/s · ≈0.1 MiB");
    }
    #[test]
    fn details_use_muxed_total_once() {
        let c = Catalog::parse(&json!({
            "format_id":"mux","ext":"webm","vcodec":"vp09","acodec":"opus",
            "duration":8,"tbr":1024,"abr":128,"filesize_approx":2097152
        }));
        let s = c.video(&Settings::default(), 0).unwrap();
        assert_eq!(c.details(&s), "WEBM · VP9 · OPUS · 1024 kb/s · ≈2.0 MiB");
    }
    #[test]
    fn details_omit_incomplete_totals() {
        let c = Catalog::parse(&json!({"formats":[
            {"format_id":"v","vcodec":"av01","acodec":"none","filesize":1048576,"tbr":800},
            {"format_id":"a","vcodec":"none","acodec":"opus"}
        ]}));
        let s = c.video(&Settings::default(), 0).unwrap();
        assert_eq!(c.details(&s), "AV1 · OPUS");
        assert_eq!(Catalog::default().details(&s), "");
    }
    #[test]
    fn exact_and_max() {
        let c = Catalog::parse(&json!({"formats":[
 {"format_id":"v","width":720,"height":1288,"vcodec":"avc1","acodec":"none"},
 {"format_id":"uhd","width":2160,"height":3840,"vcodec":"vp09","acodec":"none"},
 {"format_id":"bad","width":1080,"height":1920,"has_drm":true},
 {"format_id":"story","width":480,"height":300,"vcodec":"none","acodec":"none"},
 {"format_id":"audio","vcodec":"none","acodec":"mp4a.40.2"}]}));
        let mut p = Settings::default();
        assert_eq!(c.choices(&p), [0, 3, 6]);
        assert_eq!(c.video(&p, 0).unwrap().selector, "uhd+audio");
        assert!(c.video(&p, 4).is_none());
        p.container = 1;
        assert_eq!(c.choices(&p), [0, 3]);
        assert_eq!(c.video(&p, 3).unwrap().selector, "v+audio");
    }
    #[test]
    fn preferences() {
        let c = Catalog::parse(&json!({"formats":[
 {"format_id":"low","width":1920,"height":1080,"vcodec":"avc1","tbr":1200},
 {"format_id":"high","width":1920,"height":1080,"vcodec":"av01","tbr":2700},
 {"format_id":"small","vcodec":"none","abr":96},{"format_id":"big","vcodec":"none","abr":256}]}));
        let mut p = Settings::default();
        assert_eq!(c.video(&p, 4).unwrap().selector, "high");
        assert_eq!(c.audio(&p).unwrap().selector, "big");
        p.compact = true;
        p.economy = true;
        assert_eq!(c.video(&p, 4).unwrap().selector, "low");
        assert_eq!(c.audio(&p).unwrap().selector, "small");
        p.codec = 4;
        assert_eq!(c.video(&p, 4).unwrap().selector, "high");
    }
}
