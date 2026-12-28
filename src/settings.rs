use serde::{Deserialize, Serialize};
use std::{
    fs, io,
    path::{Path, PathBuf},
};

pub const RES: [u64; 8] = [0, 360, 480, 720, 1080, 1440, 2160, 4320];
pub const LABELS: [&str; 8] = [
    "Máxima", "360p", "480p", "720p", "1080p", "1440p", "4K", "8K",
];
pub const CODECS: [&str; 5] = ["Auto", "H.264", "HEVC", "VP9", "AV1"];
pub const RATES: [&str; 4] = ["128", "192", "256", "320"];
pub const AUDIO: [&str; 6] = ["Original", "MP3", "AAC", "WAV", "Opus", "OGG"];
pub const ICONS: usize = 4;

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default)]
pub struct Settings {
    #[serde(rename = "language", with = "locale")]
    pub spanish: bool,
    pub aria2: bool,
    pub folder: PathBuf,
    pub theme: usize,
    pub contrast: bool,
    pub large: bool,
    pub motion: bool,
    pub auto_check: bool,
    pub auto_install: bool,
    pub auto_tools: bool,
    pub auto_app: bool,
    pub concurrency: usize,
    pub resolution: usize,
    pub container: usize,
    pub codec: usize,
    pub compact: bool,
    pub audio: usize,
    pub bitrate: usize,
    pub economy: bool,
    pub strip: bool,
    pub mask: bool,
    pub remember: bool,
    pub history: Vec<String>,
    pub reveal: bool,
    pub icon: usize,
    pub mute: bool,
    pub subtitles: bool,
}
mod locale {
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(spanish: &bool, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(if *spanish { "es-ES" } else { "en-US" })
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<bool, D::Error> {
        Ok(String::deserialize(d)? == "es-ES")
    }
}

fn home() -> PathBuf {
    std::env::home_dir().unwrap_or_else(std::env::temp_dir)
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            folder: home().join("Downloads"),
            spanish: false,
            aria2: false,
            theme: 0,
            contrast: false,
            large: false,
            motion: true,
            auto_check: false,
            auto_install: false,
            auto_tools: false,
            auto_app: false,
            concurrency: 3,
            resolution: 0,
            container: 0,
            codec: 0,
            compact: false,
            audio: 0,
            bitrate: 2,
            economy: false,
            strip: false,
            mask: false,
            remember: false,
            history: Vec::new(),
            reveal: false,
            icon: 0,
            mute: false,
            subtitles: false,
        }
    }
}
impl Settings {
    pub fn destination(&self) -> String {
        match self.folder.strip_prefix(home()) {
            Ok(relative) => Path::new("~").join(relative).display().to_string(),
            Err(_) => self.folder.display().to_string(),
        }
    }
    pub fn file() -> PathBuf {
        #[cfg(target_os = "macos")]
        let root = home().join("Library/Application Support");
        #[cfg(target_os = "windows")]
        let root = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| home().join("AppData/Roaming"));
        #[cfg(target_os = "linux")]
        let root = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .unwrap_or_else(|| home().join(".config"));
        root.join("Brisa/settings.json")
    }
    pub fn load(path: &Path) -> io::Result<Self> {
        let bytes = match fs::read(path) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            r => r?,
        };
        let mut p: Self = serde_json::from_slice(&bytes)?;
        if p.theme >= 4
            || p.container >= 4
            || p.codec >= CODECS.len()
            || p.audio >= AUDIO.len()
            || p.bitrate >= RATES.len()
            || p.resolution >= RES.len()
            || !(1..=6).contains(&p.concurrency)
            || p.icon >= ICONS
            || !p.folder.is_absolute()
        {
            return Err(io::ErrorKind::InvalidData.into());
        }
        if !p.remember {
            p.history.clear()
        }
        p.history.truncate(10);
        Ok(p)
    }
    pub fn save(&self, path: &Path) -> io::Result<()> {
        let parent = path.parent().unwrap();
        fs::create_dir_all(parent)?;
        let tmp = tempfile::NamedTempFile::new_in(parent)?;
        serde_json::to_writer_pretty(tmp.as_file(), self)?;
        tmp.as_file().sync_all()?;
        tmp.persist(path)?;
        Ok(())
    }
    pub fn record(&mut self, title: &str) {
        if self.remember {
            self.history.insert(0, title.chars().take(180).collect());
            self.history.truncate(10);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("nested/settings.json");
        let legacy: Settings = serde_json::from_str(r#"{"auto_check":true}"#).unwrap();
        assert!(legacy.auto_check && !legacy.auto_install);
        assert!(!legacy.spanish && !legacy.aria2);
        assert_eq!(serde_json::to_value(&legacy).unwrap()["language"], "en-US");
        assert!(!legacy.auto_tools && !legacy.auto_app);
        assert_eq!(legacy.icon, 0);
        assert!(!Settings::default().auto_install && !Settings::default().auto_check);
        let mut s = Settings {
            spanish: true,
            aria2: true,
            theme: 2,
            contrast: true,
            large: true,
            motion: false,
            auto_check: true,
            auto_install: true,
            auto_tools: true,
            mute: false,
            subtitles: false,
            auto_app: true,
            concurrency: 4,
            resolution: 6,
            container: 2,
            codec: 4,
            compact: true,
            audio: 2,
            bitrate: 3,
            economy: true,
            strip: true,
            mask: true,
            remember: true,
            reveal: true,
            folder: dir.path().into(),
            history: vec![],
            icon: 1,
        };
        for i in 0..14 {
            s.record(&i.to_string())
        }
        s.theme = 3;
        s.save(&file).unwrap();
        assert_eq!(Settings::load(&file).unwrap().theme, 3);
        s.theme = 2;
        s.save(&file).unwrap();
        assert_eq!(Settings::load(&file).unwrap(), s);
        assert_eq!(s.history.len(), 10);
        s.remember = false;
        s.history.clear();
        s.record("private");
        s.save(&file).unwrap();
        assert!(Settings::load(&file).unwrap().history.is_empty());
        fs::write(&file, r#"{"resolution":99}"#).unwrap();
        assert!(Settings::load(&file).is_err());
    }
}
