use crate::settings::{CODECS, RES, Settings};
use serde_json::Value;

#[derive(Clone, Debug)]
struct Track {
    id: String,
    width: u64,
    height: u64,
    codec: usize,
    sound: String,
    rate: u64,
    video: bool,
    audio: bool,
    preference: i64,
    fps: u64,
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
    fn parse(f: &Value) -> Option<Self> {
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
        let video =
            v != "none" && !matches!(f["ext"].as_str(), Some("m4a" | "mp3" | "opus" | "ogg"));
        let audio = sound != "none";
        if !video && !audio {
            return None;
        }
        Some(Self {
            id: id.into(),
            width: number("width"),
            height: number("height"),
            codec: codec(v),
            sound: sound.into(),
            rate: number("tbr").max(number(if video { "vbr" } else { "abr" })),
            video,
            audio,
            preference: f["language_preference"].as_i64().unwrap_or(-1),
            fps: number("fps"),
        })
    }
    fn resolution(&self) -> u64 {
        self.width.min(self.height)
    }
}

#[derive(Default, Debug)]
pub struct Catalog(Vec<Track>);
#[derive(Clone, Debug)]
pub struct Selection {
    pub selector: String,
    pub width: u64,
    pub height: u64,
    pub codec: usize,
    pub audio: bool,
}
impl Selection {
    pub fn merge_format(&self, container: usize) -> &'static str {
        match container {
            1 => "mp4",
            0 if matches!(self.codec, 1 | 2 | 4) => "mp4/mkv",
            _ => "mkv",
        }
    }

    pub fn detail(&self) -> String {
        let mut parts = Vec::new();
        if self.width.min(self.height) > 0 {
            parts.push(format!("{} × {}", self.width, self.height))
        }
        if self.codec != 0 {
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
        Self(
            meta["formats"]
                .as_array()
                .map(|v| v.as_slice())
                .unwrap_or_else(|| std::slice::from_ref(meta))
                .iter()
                .filter_map(Track::parse)
                .collect(),
        )
    }
    pub fn has_video(&self) -> bool {
        self.0.iter().any(|t| t.video)
    }
    fn sound(&self, economy: bool, mp4: bool, standalone: bool) -> Option<&Track> {
        self.0
            .iter()
            .filter(|t| {
                t.audio
                    && (!standalone || !t.video)
                    && (!mp4 || aac(&t.sound) || t.sound.is_empty())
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
        let t = self.sound(p.economy, false, false)?;
        Some(Selection {
            selector: t.id.clone(),
            width: 0,
            height: 0,
            codec: 0,
            audio: true,
        })
    }
    pub fn video(&self, p: &Settings, index: usize) -> Option<Selection> {
        let target = RES[index];
        let mp4 = p.container == 1;
        let separate = self.sound(false, mp4, true);
        let has_sound = self.0.iter().any(|t| t.audio);
        let t = self
            .0
            .iter()
            .filter(|t| {
                t.video
                    && (target == 0 || t.resolution() == target)
                    && (!mp4 || t.codec != 3 && (!t.audio || t.sound.is_empty() || aac(&t.sound)))
                    && (t.audio || separate.is_some() || !has_sound)
            })
            .max_by_key(|t| {
                (
                    t.resolution(),
                    t.width.saturating_mul(t.height),
                    p.codec != 0 && t.codec == p.codec,
                    t.rate != 0,
                    if p.compact { 0 } else { t.fps },
                    if p.compact { u64::MAX - t.rate } else { t.rate },
                )
            })?;
        let mut selector = t.id.clone();
        if !t.audio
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
            audio: t.audio || separate.is_some(),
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
