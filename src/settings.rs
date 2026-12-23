use serde::{Deserialize, Serialize};
use std::{
    fs, io,
    path::{Path, PathBuf},
};

pub const RES: [u64; 7] = [0, 360, 480, 720, 1080, 1440, 2160];
pub const LABELS: [&str; 7] = ["Máxima", "360p", "480p", "720p", "1080p", "1440p", "4K"];
pub const CODECS: [&str; 5] = ["Auto", "H.264", "HEVC", "VP9", "AV1"];
pub const RATES: [&str; 4] = ["128", "192", "256", "320"];
pub const AUDIO: [&str; 3] = ["Original", "MP3", "AAC"];

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default)]
pub struct Settings {
    pub folder: PathBuf,
    pub theme: usize,
    pub contrast: bool,
    pub large: bool,
    pub motion: bool,
    pub auto_check: bool,
    pub auto_install: bool,
    pub auto_tools: bool,
    pub auto_app: bool,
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
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            folder: PathBuf::from(std::env::var_os("HOME").unwrap()).join("Downloads"),
            theme: 0,
            contrast: false,
            large: false,
            motion: true,
            auto_check: false,
            auto_install: false,
            auto_tools: false,
            auto_app: false,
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
        }
    }
}
impl Settings {
    pub fn file() -> PathBuf {
        PathBuf::from(std::env::var_os("HOME").unwrap())
            .join("Library/Application Support/Brisa/settings.json")
    }
    pub fn load(path: &Path) -> io::Result<Self> {
        let bytes = match fs::read(path) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            r => r?,
        };
        let mut p: Self = serde_json::from_slice(&bytes)?;
        if p.theme >= 3
            || p.container >= 3
            || p.codec >= CODECS.len()
            || p.audio >= AUDIO.len()
            || p.bitrate >= RATES.len()
            || p.resolution >= RES.len()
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
        assert!(!legacy.auto_tools && !legacy.auto_app);
        assert!(!Settings::default().auto_install && !Settings::default().auto_check);
        let mut s = Settings {
            theme: 2,
            contrast: true,
            large: true,
            motion: false,
            auto_check: true,
            auto_install: true,
            auto_tools: true,
            auto_app: true,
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
        };
        for i in 0..14 {
            s.record(&i.to_string())
        }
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
